# syntax=docker/dockerfile:1
#
# The image of the Ceiba server: the API alone, for a deployment where the
# web interface is served apart from it (D59). Built from the root of the
# repository, which holds the whole Cargo workspace:
#
#   docker build -f apps/server/Dockerfile -t ceiba-server .
#
# Configured with the variables of apps/server/.env.example, set by the
# platform that runs it; it listens on 0.0.0.0:8080.

FROM rust:1.97-slim-trixie AS build
WORKDIR /src
COPY . .
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --release --locked -p ceiba-server \
    && cp target/release/ceiba-server /ceiba-server \
    && mkdir /backups

# Only the C runtime the binary links against, without a shell, as a user
# without privileges.
FROM gcr.io/distroless/cc-debian13:nonroot
COPY --from=build /ceiba-server /usr/local/bin/ceiba-server
# For a volume with the daily backups (E13-4): it takes this owner. They are
# only made with CEIBA_BACKUP_DIR=/var/lib/ceiba/backups.
COPY --from=build --chown=nonroot:nonroot /backups /var/lib/ceiba/backups
ENV CEIBA_LISTEN=0.0.0.0:8080
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/ceiba-server"]
