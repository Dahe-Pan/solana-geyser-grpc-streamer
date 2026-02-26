# ------------------------------------------------------------------------------
# Simulation Context: Feb 10, 2026 - Mainland China (Restricted Network)
# Using rust:1.75-bullseye to match Solana 1.18.x ABI compatibility.
# ------------------------------------------------------------------------------
FROM rust:1.83-bullseye AS builder

# Network resilience for apt under unstable/censored links
RUN sed -i 's|http://deb.debian.org/debian|https://mirrors.aliyun.com/debian|g' /etc/apt/sources.list && \
    sed -i 's|http://security.debian.org/debian-security|https://mirrors.aliyun.com/debian-security|g' /etc/apt/sources.list

# Install Protobuf compiler required by Tonic (gRPC)
RUN apt-get -o Acquire::Retries=5 -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30 update && \
    apt-get -o Acquire::Retries=5 -o Acquire::http::Timeout=30 -o Acquire::https::Timeout=30 install -y protobuf-compiler libprotobuf-dev build-essential && \
    rm -rf /var/lib/apt/lists/*

# Network Fix: Use Rsproxy for crates.io to bypass GFW via sparse registry
ENV CARGO_REGISTRIES_CRATES_IO_PROTOCOL=sparse
RUN mkdir -p $HOME/.cargo && \
    echo '[source.crates-io]\n\
replace-with = "rsproxy"\n\
\n\
[source.rsproxy]\n\
registry = "sparse+https://rsproxy.cn/index/"' > $HOME/.cargo/config.toml

WORKDIR /usr/src/app

# Copy dependency files first for caching
COPY Cargo.toml Cargo.lock build.rs ./
COPY proto ./proto
COPY src ./src

# Build the dynamic library (.so) for release
RUN cargo build --release --locked