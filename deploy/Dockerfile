# Svale's server.  Build from the project's folder:
#   docker build -f deploy/Dockerfile -t svale-server .
FROM alpine:3.25 AS build
RUN apk add --no-cache rust cargo musl-dev gcc pkgconf gstreamer-dev gst-plugins-base-dev
WORKDIR /src
COPY . .
RUN cargo build --locked --release -p svale-relay -p svale-media --bin svale-relay --bin svale-packager

FROM alpine:3.25
RUN apk add --no-cache ffmpeg gst-plugins-good gst-plugins-bad gst-plugins-rs-isobmff gstreamer-tools tini \
 && gst-inspect-1.0 isofmp4mux > /dev/null && gst-inspect-1.0 srtsrc > /dev/null \
 && adduser -D -u 1000 svale && install -d -o svale -g svale /data
COPY --from=build /src/target/release/svale-relay /src/target/release/svale-packager /usr/local/bin/
USER svale
ENV SVALE_DATA=/data
VOLUME /data
EXPOSE 8080/tcp 9001-9050/udp
HEALTHCHECK --interval=30s --timeout=5s --start-period=20s CMD wget -qO /dev/null http://127.0.0.1:8080/healthz || exit 1
ENTRYPOINT ["tini", "--", "svale-relay"]
CMD ["serve", "--listen", "0.0.0.0:8080"]
