#!/bin/sh
# Test-only certificates for the PostgreSQL with TLS of docker-compose.yml
# (profile `tls`) and for `tests/postgres_tls.rs` (D60): a CA of their own and
# a certificate for `localhost` signed by it, valid for 30 days. Never for a
# real server. Run it from the root of the repository:
#
#   sh crates/adapters/storage-sql/tests/postgres-tls-certs.sh
#
# It writes them to target/postgres-tls/, which git ignores.
set -eu

dir=target/postgres-tls
mkdir -p "$dir"
cd "$dir"

openssl req -x509 -newkey rsa:2048 -nodes -days 30 -subj "/CN=Ceiba test CA" \
    -addext "basicConstraints=critical,CA:TRUE" \
    -addext "keyUsage=critical,keyCertSign,cRLSign" \
    -keyout ca.key -out ca.crt 2>/dev/null

openssl req -newkey rsa:2048 -nodes -subj "/CN=localhost" \
    -keyout server.key -out server.csr 2>/dev/null
cat > server.ext <<EOF
subjectAltName=DNS:localhost
basicConstraints=critical,CA:FALSE
keyUsage=critical,digitalSignature,keyEncipherment
extendedKeyUsage=serverAuth
EOF
openssl x509 -req -in server.csr -CA ca.crt -CAkey ca.key -CAcreateserial \
    -days 30 -extfile server.ext -out server.crt 2>/dev/null

echo "Test certificates for PostgreSQL in $dir"
