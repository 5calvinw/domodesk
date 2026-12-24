FROM rust:1-slim-trixie AS build
WORKDIR /src
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --release --locked

FROM debian:trixie-slim
COPY --from=build /src/target/release/domodesk-server /usr/local/bin/
USER 1000:1000
CMD ["domodesk-server"]
