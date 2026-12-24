# syntax=docker/dockerfile:1
#
# The image of the web interface: its static files behind nginx, apart from
# the server (D59). The address of the API is fixed when it is built, so the
# image is built once per environment. From the root of the repository:
#
#   docker build -f apps/web/Dockerfile \
#     --build-arg CEIBA_API_URL=https://api.example.com -t ceiba-web .
#
# The server must give this interface's origin CORS (CEIBA_ALLOWED_ORIGINS),
# and both must be on the same site, such as app.example.com and
# api.example.com, for the session cookie to travel (D59).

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
ARG CEIBA_API_URL
RUN test -n "$CEIBA_API_URL" \
    || { echo "Set --build-arg CEIBA_API_URL=https://… (the origin of the API)" >&2; exit 1; }
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cd apps/web && trunk build --release
# The Content-Security-Policy of nginx.conf (D61): the hash of each script
# Trunk writes inside index.html (everything between its tags, as the
# browser hashes it) and the API's origin, in place of the markers.
RUN cd apps/web \
    && perl -0777 -ne 'my $n = 0; while (/<script\b([^>]*)>(.*?)<\/script>/sg) { next if $1 =~ / src=/; open my $f, ">", "/tmp/inline-" . $n++ . ".js" or die; print $f $2; close $f }' dist/index.html \
    && hashes="" \
    && for script in /tmp/inline-*.js; do \
         [ -e "$script" ] || continue; \
         hashes="$hashes 'sha256-$(openssl dgst -sha256 -binary "$script" | base64 -w0)'"; \
       done \
    && sed -e "s|__SCRIPT_HASHES__|${hashes# }|" -e "s|__API_ORIGIN__|${CEIBA_API_URL%/}|g" \
         nginx.conf > /nginx.conf \
    && grep -q "script-src 'self' 'wasm-unsafe-eval' 'sha256-" /nginx.conf

FROM nginxinc/nginx-unprivileged:1.28-alpine
COPY --from=build /nginx.conf /etc/nginx/conf.d/default.conf
COPY --from=build /src/apps/web/dist /usr/share/nginx/html
EXPOSE 8080
