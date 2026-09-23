#!/usr/bin/env bash
set -e

cd web
npm run build
cd ..
cargo build --release
./target/release/portfolio