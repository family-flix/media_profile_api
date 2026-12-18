#!/usr/bin/env bash
# Build a static Linux binary, upload it with scripts/ to the NAS and (re)start
# the Docker container there. Configuration comes from .env; the remote
# $NAS_DIR/config.json and $NAS_DIR/data are kept across deployments.
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")"
if [[ -f .env ]]; then
  set -a
  source .env
  set +a
fi

: "${NAS_HOST:?Need to set NAS_HOST in .env}"
: "${NAS_PORT:=22}"
: "${NAS_DIR:?Need to set NAS_DIR in .env}"
NAS_HOST="${NAS_HOST#http://}"
NAS_HOST="${NAS_HOST#https://}"
NAS_HOST="${NAS_HOST%/}"
if [[ "$NAS_HOST" == -* || "$NAS_HOST" =~ [[:space:]] || ! "$NAS_PORT" =~ ^[0-9]+$ || "$NAS_DIR" != /* || "$NAS_DIR" == / || "$NAS_DIR" == *\'* ]]; then
  echo "Invalid NAS_HOST, NAS_PORT or NAS_DIR (must be an absolute deployment directory)." >&2
  exit 1
fi
MEDIA_PORT="${MEDIA_PORT:-3201}"
CONTAINER_NAME="${CONTAINER_NAME:-media-profile-api}"
DOCKER_BIN="${NAS_DOCKER_BIN:-/usr/local/bin/docker}"
CONFIG_PATH="$NAS_DIR/config.json"
REMOTE_DIR="$(printf '%s' "$NAS_DIR" | sed "s/'/'\\\\''/g")"

SOCKET_DIR="$(mktemp -d "${TMPDIR:-/tmp}/media-deploy.XXXXXX")"
STAGE_DIR=""
SSH_OPTS=(-p "$NAS_PORT" -o BatchMode=yes -o ConnectTimeout=10 -o ControlMaster=auto -o ControlPersist=60 -o "ControlPath=$SOCKET_DIR/socket")
if [[ -n "${NAS_SSH_KEY:-}" ]]; then
  SSH_OPTS+=(-i "$NAS_SSH_KEY")
fi
cleanup() {
  ssh "${SSH_OPTS[@]}" -O exit "$NAS_HOST" >/dev/null 2>&1 || true
  rm -rf "$SOCKET_DIR"
  [[ -n "$STAGE_DIR" ]] && rm -rf "$STAGE_DIR"
}
trap cleanup EXIT

echo "Checking $NAS_HOST:$NAS_DIR..."
REMOTE_ARCH="$(ssh "${SSH_OPTS[@]}" "$NAS_HOST" "uname -m")"
case "$REMOTE_ARCH" in
  x86_64|amd64)
    TARGET="x86_64-unknown-linux-musl"
    CC_BIN="x86_64-linux-musl-gcc"
    AR_BIN="x86_64-linux-musl-ar"
    ;;
  aarch64|arm64)
    TARGET="aarch64-unknown-linux-musl"
    CC_BIN="aarch64-linux-musl-gcc"
    AR_BIN="aarch64-linux-musl-ar"
    ;;
  *)
    echo "Unsupported remote architecture: $REMOTE_ARCH" >&2
    exit 1
    ;;
esac
for tool in "$CC_BIN" "$AR_BIN"; do
  if ! command -v "$tool" >/dev/null 2>&1; then
    echo "Missing cross-compiler tool: $tool" >&2
    exit 1
  fi
done
if ! ssh "${SSH_OPTS[@]}" "$NAS_HOST" "test -f '$CONFIG_PATH'"; then
  echo "Missing $CONFIG_PATH on NAS; create a NAS config.json first." >&2
  exit 1
fi
if ! ssh "${SSH_OPTS[@]}" "$NAS_HOST" "test -x '$DOCKER_BIN'"; then
  echo "Docker binary not found at $DOCKER_BIN on NAS (override with NAS_DOCKER_BIN)." >&2
  exit 1
fi

if ! rustup target list --installed | grep -qx "$TARGET"; then
  echo "Installing Rust target $TARGET..."
  rustup target add "$TARGET"
fi
TARGET_ENV_SUFFIX="$(printf '%s' "$TARGET" | tr '[:lower:]-' '[:upper:]_')"
LINKER_ENV="CARGO_TARGET_${TARGET_ENV_SUFFIX}_LINKER"
echo "Building Linux/$REMOTE_ARCH ($TARGET)..."
export "CC_${TARGET//-/_}=$CC_BIN"
export "AR_${TARGET//-/_}=$AR_BIN"
export "$LINKER_ENV=$CC_BIN"
export RUSTFLAGS="-C strip=symbols"
cargo build --release --locked --target "$TARGET"
BINARY="target/$TARGET/release/media-profile-api"
test -s "$BINARY"

STAGE_DIR="$(mktemp -d "${TMPDIR:-/tmp}/media-build.XXXXXX")"
mkdir -p "$STAGE_DIR/build"
cp "$BINARY" "$STAGE_DIR/build/media-profile-api"
cp -R scripts "$STAGE_DIR/build/scripts"
find "$STAGE_DIR/build/scripts" \( -name '._*' -o -name '.DS_Store' \) -delete
if command -v xattr >/dev/null 2>&1; then
  xattr -cr "$STAGE_DIR/build" 2>/dev/null || true
fi
cat > "$STAGE_DIR/build/Dockerfile" <<'EOF'
FROM scratch
WORKDIR /app
COPY media-profile-api /app/media-profile-api
COPY scripts /app/scripts
EXPOSE 3201
ENTRYPOINT ["/app/media-profile-api", "/app/config.json"]
EOF

echo "Uploading binary and scripts..."
ssh "${SSH_OPTS[@]}" "$NAS_HOST" "mkdir -p '$REMOTE_DIR/build' '$REMOTE_DIR/data'"
COPYFILE_DISABLE=1 tar --no-mac-metadata -czf - -C "$STAGE_DIR/build" . \
  | ssh "${SSH_OPTS[@]}" "$NAS_HOST" "rm -rf '$REMOTE_DIR/build/scripts' '$REMOTE_DIR/build/media-profile-api' && tar xzf - -C '$REMOTE_DIR/build'"

if [[ -z "${NAS_SUDO_PASSWORD:-}" ]]; then
  if [[ -t 0 ]]; then
    read -r -s -p "NAS sudo password for $NAS_HOST: " NAS_SUDO_PASSWORD
    echo
  else
    echo "Set NAS_SUDO_PASSWORD in the environment or .env for non-interactive docker access." >&2
    exit 1
  fi
fi

run_remote_sudo() {
  local script="$1"
  { printf '%s\n' "$NAS_SUDO_PASSWORD"; printf '%s\n' "$script"; } \
    | ssh "${SSH_OPTS[@]}" "$NAS_HOST" "sudo -S -p '' bash -s"
}

echo "Building image and restarting container..."
run_remote_sudo "set -euo pipefail
cd '$REMOTE_DIR/build'
DOCKER_BUILDKIT=1 $DOCKER_BIN build -t media-profile-api:local .
$DOCKER_BIN network inspect ${MEDIA_NETWORK:-media-profile-net} >/dev/null 2>&1 || $DOCKER_BIN network create ${MEDIA_NETWORK:-media-profile-net}
$DOCKER_BIN rm -f $CONTAINER_NAME >/dev/null 2>&1 || true
$DOCKER_BIN run -d --name $CONTAINER_NAME --network ${MEDIA_NETWORK:-media-profile-net} --restart unless-stopped \
  -p ${MEDIA_PORT}:${MEDIA_PORT} \
  -v '$REMOTE_DIR/config.json:/app/config.json:ro' \
  -v '$REMOTE_DIR/build/scripts:/app/scripts:ro' \
  -v '$REMOTE_DIR/data:/data' \
  media-profile-api:local"

echo "Checking health..."
for ((attempt = 0; attempt < 30; attempt++)); do
  sleep 1
  if body="$(ssh "${SSH_OPTS[@]}" "$NAS_HOST" "curl -fsS --max-time 5 http://127.0.0.1:${MEDIA_PORT}/health" 2>/dev/null)"; then
    printf '%s\n' "$body" | head -c 400
    echo
    echo "Deployment complete."
    exit 0
  fi
done
echo "Health check failed. Recent container logs:" >&2
run_remote_sudo "$DOCKER_BIN logs --tail 50 $CONTAINER_NAME" >&2 || true
exit 1
