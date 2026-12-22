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
ARG TRUNK_VERSION=0.22.2
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates curl \
    && rm -rf /var/lib/apt/lists/* \
    && rustup target add wasm32-unknown-unknown \
    && curl -fsSL "https://github.com/trunk-rs/trunk/releases/download/v${TRUNK_VERSION}/trunk-$(uname -m)-unknown-linux-gnu.tar.gz" \
    | tar -xz -C /usr/local/bin trunk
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
