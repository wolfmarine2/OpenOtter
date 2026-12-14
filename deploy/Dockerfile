FROM rust:1-slim-bookworm AS build
RUN --mount=type=bind,target=/src,rw \
    --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cd /src && cargo build --locked --release -p openotter-server && \
    cp target/release/openotter-server /usr/local/bin/openotter-server

FROM debian:bookworm-slim
RUN mkdir -p /var/lib/openotter && chown 10001:10001 /var/lib/openotter
COPY --from=build /etc/ssl/certs/ca-certificates.crt /etc/ssl/certs/ca-certificates.crt
COPY --from=build /usr/local/bin/openotter-server /usr/local/bin/
COPY LICENSE NOTICE /usr/share/doc/openotter/
ENV OPENOTTER_BIND=0.0.0.0:3000 OPENOTTER_DB=/var/lib/openotter/openotter.sqlite3
USER 10001:10001
WORKDIR /var/lib/openotter
EXPOSE 3000
ENTRYPOINT ["/usr/local/bin/openotter-server"]
