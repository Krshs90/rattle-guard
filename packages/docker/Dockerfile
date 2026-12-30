# The image at ghcr.io/proofgap/rattle-guard. The build's folder has the release's
# own programs for Linux, as `amd64/rattle-guard` and `arm64/rattle-guard`.
FROM alpine:3
# For `--diff`, which compares with another commit.
RUN apk add --no-cache git \
  && git config --system --add safe.directory '*'
ARG TARGETARCH
COPY --chmod=755 ${TARGETARCH}/rattle-guard /usr/local/bin/rattle-guard
WORKDIR /work
ENTRYPOINT ["rattle-guard"]
CMD ["scan", "."]
