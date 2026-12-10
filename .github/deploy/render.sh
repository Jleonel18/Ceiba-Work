#!/usr/bin/env bash
# Deploys the images of a commit on Render (D62), from cd.yml:
#
#   bash .github/deploy/render.sh <application image>
#   bash .github/deploy/render.sh <API image> <interface image>
#
# Each image goes to a Render web service of the kind "existing image" whose
# image is the same repository (only the tag changes): Render refuses any
# other. With two services, the API goes first and must be live before the
# interface is deployed. Render keeps the previous version serving while a
# deploy is in progress, and if it fails.
#
# Reads from the environment:
#   RENDER_API_KEY         Secret. Account Settings → API Keys.
#   RENDER_SERVICE_ID      Id of the service of the application, or of the
#                          API with two services (srv-…, in its URL).
#   RENDER_WEB_SERVICE_ID  Only with two services: id of the interface's.
#   RENDER_DEPLOY_TIMEOUT  Seconds to wait for each one. 900 by default.
set -euo pipefail

usage="usage: render.sh <application image> | <API image> <interface image>"
[ "$#" -eq 1 ] || [ "$#" -eq 2 ] || { echo "$usage" >&2; exit 2; }

required="RENDER_API_KEY RENDER_SERVICE_ID"
[ "$#" -eq 2 ] && required="$required RENDER_WEB_SERVICE_ID"
missing=""
for name in $required; do
  [ -n "${!name:-}" ] || missing="$missing $name"
done
if [ -n "$missing" ]; then
  echo "::error::Set in the variables and secrets of GitHub Actions:$missing"
  exit 1
fi

api=https://api.render.com/v1
timeout=${RENDER_DEPLOY_TIMEOUT:-900}

render() {
  curl -fsS --retry 3 --retry-all-errors \
    -H "Authorization: Bearer $RENDER_API_KEY" \
    -H "Accept: application/json" "$@"
}

# Starts the deploy of one image on one service and waits until it is live.
deploy() {
  local service=$1 image=$2 body id status waited=0
  echo "Deploying $image on $service"
  body=$(render -X POST -H "Content-Type: application/json" \
    -d "$(jq -n --arg image "$image" '{imageUrl: $image}')" \
    "$api/services/$service/deploys")
  id=$(printf '%s' "$body" | jq -r '.id // empty' 2>/dev/null || true)
  # A queued deploy (202) may come without a body: it is the latest one.
  if [ -z "$id" ]; then
    id=$(render "$api/services/$service/deploys?limit=1" | jq -r '.[0].deploy.id // empty')
  fi
  if [ -z "$id" ]; then
    echo "::error::Render gave no deploy for $service"
    exit 1
  fi

  while :; do
    status=$(render "$api/services/$service/deploys/$id" | jq -r '.status')
    case "$status" in
      live)
        echo "$service: $id is live"
        return 0
        ;;
      build_failed | update_failed | pre_deploy_failed | canceled | deactivated)
        echo "::error::$service: deploy $id ended as $status; the previous version keeps serving."
        exit 1
        ;;
    esac
    if [ "$waited" -ge "$timeout" ]; then
      echo "::error::$service: deploy $id still $status after ${timeout}s"
      exit 1
    fi
    echo "$service: $status"
    sleep 10
    waited=$((waited + 10))
  done
}

deploy "$RENDER_SERVICE_ID" "$1"
if [ "$#" -eq 2 ]; then
  deploy "$RENDER_WEB_SERVICE_ID" "$2"
fi
