FROM --platform=$BUILDPLATFORM rust:1-trixie@sha256:df62ac7989cb1de3fe91497ed50fdb5148534baafcb75bdabef0a5f7b965f7a2 AS rust
WORKDIR /spell

FROM rust AS sources
COPY --parents crates/spell-gen/prepare.sh crates/spell-gen/data ./
RUN crates/spell-gen/prepare.sh

FROM rust AS chef
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/tools \
    cargo install --locked --target-dir /tools cargo-chef --version 0.1.78

FROM chef AS planner
COPY --parents Cargo.toml Cargo.lock crates ./
RUN cargo chef prepare

FROM chef AS indexes
RUN --mount=from=planner,source=/spell/recipe.json,target=/spell/recipe.json \
    --mount=type=cache,target=/usr/local/cargo/registry \
    cargo chef cook --release --locked -p spell-gen
COPY --parents Cargo.toml Cargo.lock crates/*/Cargo.toml \
    crates/spell-gen/src crates/spell-db/src crates/spell-text/src ./
RUN --mount=type=cache,target=/usr/local/cargo/registry cargo build --release --locked -p spell-gen
RUN --network=none --mount=from=sources,source=/spell/.cache/spell-gen,target=/sources \
    target/release/spell-gen --cache /sources --output /indexes

FROM chef AS wasm
RUN apt-get update && apt-get install -y --no-install-recommends clang llvm && \
    rm -rf /var/lib/apt/lists/*
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/tools \
    rustup target add wasm32-unknown-unknown && \
    cargo install --locked --target-dir /tools cargo-make --version 0.37.24
RUN --mount=from=planner,source=/spell/recipe.json,target=/spell/recipe.json \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/tools \
    cargo chef cook --release --locked -p spell-wasm --target wasm32-unknown-unknown && \
    package=$(cargo pkgid --locked -p wasm-bindgen) && \
    cargo install --locked --target-dir /tools wasm-bindgen-cli --version "${package##*@}"
COPY --parents Cargo.toml Cargo.lock Makefile.toml crates/*/Cargo.toml \
    crates/spell/src crates/spell-db/src crates/spell-text/src crates/spell-wasm/src ./
RUN --mount=type=cache,target=/usr/local/cargo/registry cargo make --profile release wasm

FROM --platform=$BUILDPLATFORM node:24-trixie-slim@sha256:dba4ec110a0d6a2f5c030319586a231e634325e344b80577e25f9cbf303aa6f7 AS frontend
WORKDIR /spell
COPY --parents package.json pnpm-lock.yaml pnpm-workspace.yaml web/package.json ./
RUN --mount=type=cache,target=/pnpm/store \
    npm install --global "$(node -p 'require("./package.json").packageManager')" && \
    pnpm install --frozen-lockfile --store-dir=/pnpm/store
COPY --parents *.config.ts web ./
COPY --from=indexes /indexes/ web/public/indexes/en/
COPY --from=wasm /spell/web/wasm/ web/wasm/
RUN --network=none pnpm build

FROM caddy:2@sha256:ba5419d52b77fc3e52d78418342ed27f009d9d36dbae790d12a5dfbbde1b4ab7 AS caddy
FROM scratch AS runtime
COPY --parents --from=caddy /usr/bin/caddy /etc/mime.types /
COPY Caddyfile /etc/caddy/Caddyfile
COPY --from=frontend /spell/web/dist/ /srv/
EXPOSE 80
CMD ["/usr/bin/caddy", "run", "--config", "/etc/caddy/Caddyfile"]
