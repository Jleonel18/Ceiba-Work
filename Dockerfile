# syntax=docker/dockerfile:1
#
# The whole Ceiba application in one image: the server, which also serves the
# web interface from its own origin (D31, D62). One service, one address, no
# CORS and no domain of your own: the session cookie travels because the
# interface and the API share the origin. From the root of the repository:
#
#   docker build -t ceiba .
#
# Configured as apps/server/Dockerfile, with the variables of
# apps/server/.env.example, except CEIBA_WEB_DIR, which this image sets. It
# listens on 0.0.0.0:8080. To deploy the API and the interface apart, use
# apps/server/Dockerfile and apps/web/Dockerfile instead (D59).

FROM rust:1.97-slim-trixie AS build
# The checksums below are for this version; update both if you change it.
ARG TRUNK_VERSION=0.22.2
ARG TRUNK_SHA256_x86_64=26fca8a9952e46cd7d8b8b9a2e2c1786c090fc14b8e10b6678ab4d0f9f1a385f
ARG TRUNK_SHA256_aarch64=be7b50f2d24e9cfbaea5551be2abf3fbabac10412113213a8efe94448e514414
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown \
    && arch="$(uname -m)" \
    && case "$arch" in \
         x86_64) sha="$TRUNK_SHA256_x86_64" ;; \
         aarch64) sha="$TRUNK_SHA256_aarch64" ;; \
         *) echo "unsupported architecture for trunk: $arch" >&2; exit 1 ;; \
       esac \
    && curl -fsSL -o /tmp/trunk.tar.gz "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-${arch}-unknown-linux-gnu.tar.gz" \
    && echo "${sha}  /tmp/trunk.tar.gz" | sha256sum -c - \
    && tar -xz -C /usr/local/bin -f /tmp/trunk.tar.gz trunk \
    && rm /tmp/trunk.tar.gz
WORKDIR /src
COPY . .
# Without CEIBA_API_URL the interface calls its own origin (D59), which is
# this server's.
ENV CEIBA_API_URL=
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    (cd apps/web && trunk build --release) \
    && cargo build --release --locked -p ceiba-server \
    && cp target/release/ceiba-server /ceiba-server \
    && mkdir /backups

# Only the C runtime the binary links against, without a shell, as a user
# without privileges.
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /ceiba-server /usr/local/bin/ceiba-server
COPY --from=build /src/apps/web/dist /usr/share/ceiba/web
# For a volume with the daily backups (E13-4): it takes this owner. They are
# only made with CEIBA_BACKUP_DIR=/var/lib/ceiba/backups.
COPY --from=build --chown=nonroot:nonroot /backups /var/lib/ceiba/backups
ENV CEIBA_LISTEN=0.0.0.0:8080
ENV CEIBA_WEB_DIR=/usr/share/ceiba/web
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/ceiba-server"]
