#!/bin/sh
# Starts the server with the benchmark environment mapped onto Laravel's settings.
#
# Laravel reads its address from SERVER_HOST and SERVER_PORT, and runs on a default Tokio runtime,
# which takes its worker count from TOKIO_WORKER_THREADS.
set -eu

export SERVER_HOST=127.0.0.1
export SERVER_PORT="${PORT:-8000}"
if [ "${BENCH_THREADS:-0}" != 0 ]; then
    export TOKIO_WORKER_THREADS="$BENCH_THREADS"
fi

exec "$@"
