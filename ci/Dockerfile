FROM debian:trixie-slim AS builder

ENV DEBIAN_FRONTEND=noninteractive

RUN printf 'path-exclude /usr/share/doc/*\npath-exclude /usr/share/man/*\npath-exclude /usr/share/info/*\npath-exclude /usr/share/locale/*\n' \
      > /etc/dpkg/dpkg.cfg.d/01-nodoc

# clang and zlib build crates/snrt; bc runs `just check`; python3 runs the scripts; nodejs runs
# `just web-test`; OpenJDK 25 runs the JVM backend's tests.
RUN apt-get update -yqq && apt-get install -yqq --no-install-recommends \
        build-essential clang zlib1g-dev curl ca-certificates git bc python3 nodejs \
        openjdk-25-jdk-headless \
    && apt-get clean && rm -rf /var/lib/apt/lists/*

ARG JUST_VERSION=1.58.0
ARG JUST_SHA256=4a5cc2f53e6f0f8c59092a6cc38291eb729d46a7dd95d3ae582008881b84931d
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/casey/just/releases/download/${JUST_VERSION}/just-${JUST_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
        -o /tmp/just.tar.gz && \
    echo "${JUST_SHA256}  /tmp/just.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/just.tar.gz -C /usr/local/bin just && \
    rm /tmp/just.tar.gz && \
    just --version

# cargo-nextest runs the test binaries of `just test` in parallel.
ARG NEXTEST_VERSION=0.9.150
ARG NEXTEST_SHA256=84f0f9ba75d0b6fa117bc418d49747ba78e20e4583057f6fa628f1b17c17234d
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/nextest-rs/nextest/releases/download/cargo-nextest-${NEXTEST_VERSION}/cargo-nextest-${NEXTEST_VERSION}-x86_64-unknown-linux-musl.tar.gz" \
        -o /tmp/nextest.tar.gz && \
    echo "${NEXTEST_SHA256}  /tmp/nextest.tar.gz" | sha256sum -c - && \
    tar -xzf /tmp/nextest.tar.gz -C /usr/local/bin cargo-nextest && \
    rm /tmp/nextest.tar.gz

# Coursier fetches the Maven dependencies of `--dep`, the REPL dependency tests and the compiler
# jars of `just bootstrap-report`, which call it `coursier`.
ARG COURSIER_VERSION=2.1.26
ARG COURSIER_SHA256=348e37bc2a8c706640e6b032c4551a0e055a7f1537485b4a91540e9d3598ec6d
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/coursier/coursier/releases/download/v${COURSIER_VERSION}/cs-x86_64-pc-linux.gz" \
        -o /tmp/cs.gz && \
    echo "${COURSIER_SHA256}  /tmp/cs.gz" | sha256sum -c - && \
    gunzip -c /tmp/cs.gz > /usr/local/bin/cs && \
    chmod +x /usr/local/bin/cs && \
    ln -s /usr/local/bin/cs /usr/local/bin/coursier && \
    rm /tmp/cs.gz

ARG RUST_VERSION=1.99.1
ENV PATH="/root/.cargo/bin:$PATH"

RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | \
        sh -s -- -y --profile minimal --default-toolchain ${RUST_VERSION} && \
    rustup component add rustfmt clippy && \
    rustup target add wasm32-unknown-unknown && \
    rm -rf /root/.cargo/registry /root/.cargo/git

# The builder plus what compiles Scala Native's unit tests (`just ci-suite`), and the `ping`
# and `en_US.UTF-8` locale the tests use; rsync, zip and sbt build the library oracle and
# `coursier` runs Scala Native's linker (`just ci-lib`).
FROM builder AS suite

RUN apt-get update -yqq && apt-get install -yqq --no-install-recommends \
        cpio iputils-ping locales rsync zip unzip \
    && localedef -i en_US -f UTF-8 en_US.UTF-8 \
    && apt-get clean && rm -rf /var/lib/apt/lists/*

# Scala Native's build compiles its libraries against JDK 17 (ADR 0095), which trixie lacks.
ARG JDK17_VERSION=17.0.21.1_2
ARG JDK17_TAG=jdk-17.0.21.1%2B2
ARG JDK17_SHA256=0b0ac5eab6db6abaec68c9913bcddb31321e5da411c45073d520d9c125e6f7b4
ENV JAVA_HOME=/opt/jdk-17
ENV PATH="${JAVA_HOME}/bin:$PATH"
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/adoptium/temurin17-binaries/releases/download/${JDK17_TAG}/OpenJDK17U-jdk_x64_linux_hotspot_${JDK17_VERSION}.tar.gz" \
        -o /tmp/jdk.tar.gz && \
    echo "${JDK17_SHA256}  /tmp/jdk.tar.gz" | sha256sum -c - && \
    mkdir -p /opt/jdk-17 && tar -xzf /tmp/jdk.tar.gz -C /opt/jdk-17 --strip-components=1 && \
    rm /tmp/jdk.tar.gz && \
    java -version

ARG SBT_VERSION=1.12.9
ARG SBT_SHA256=94d2eda5486d343aebb24c675368c2d220880bbe540457917b65a844d7cb061c
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/sbt/sbt/releases/download/v${SBT_VERSION}/sbt-${SBT_VERSION}.tgz" \
        -o /tmp/sbt.tgz && \
    echo "${SBT_SHA256}  /tmp/sbt.tgz" | sha256sum -c - && \
    tar -xzf /tmp/sbt.tgz -C /opt && \
    ln -s /opt/sbt/bin/sbt /usr/local/bin/sbt && \
    rm /tmp/sbt.tgz

ARG SCALA_CLI_VERSION=1.14.0
ARG SCALA_CLI_SHA256=7a55547894ecbc9cbf8682c5b2eb3680df0a305dc490e80a491ab873601baaa7
RUN curl --proto '=https' --tlsv1.2 -sSfL \
        "https://github.com/VirtusLab/scala-cli/releases/download/v${SCALA_CLI_VERSION}/scala-cli-x86_64-pc-linux.gz" \
        -o /tmp/scala-cli.gz && \
    echo "${SCALA_CLI_SHA256}  /tmp/scala-cli.gz" | sha256sum -c - && \
    gunzip -c /tmp/scala-cli.gz > /usr/local/bin/scala-cli && \
    chmod +x /usr/local/bin/scala-cli && \
    rm /tmp/scala-cli.gz
