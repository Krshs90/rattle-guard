# The tools that compare.py runs. Building needs the network. Running has none.
#
# Each is fixed to a commit, so a later change to its code can't reach you.
ARG BASE=ubuntu:24.04
FROM ${BASE}

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates cargo-1.89 git nodejs python3 && rm -rf /var/lib/apt/lists/*

ENV PATH=/usr/lib/rust-1.89/bin:$PATH

RUN set -eu; mkdir /tools; cd /tools; \
    get() { git init -q "$1"; git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3"; git -C "$1" checkout -q FETCH_HEAD; }; \
    get rattle-lens Aschere1/rattle-lens 9bc1a5b37d8b837250334882b31b71074a9966d1; \
    get rattle-assure EuanSmith2/rattle-assure 2d72588a682f7a4253bef6eb71efedf4ab620a66; \
    get rattle-audit dhruvildarji/rattle-audit 4306e18bbd37bfb8b3f653facd9526126a10e77d; \
    get rattle-specguard DevModee/rattle-specguard d585cda62c8536f6a92def548880442794efaa92; \
    get rattlekit ohernandezdev/rattlekit 0b2aad46ce55fd175fe705db236d9339a30795b7; \
    get codeql-rattle flisk-sh/codeql-rattle 0c4402397e8ed0495f8ac41a80506916f012f191

COPY rattle-guard /tools/rattle-guard
RUN cd /tools/rattle-guard && cargo build --release --locked
RUN cd /tools/rattle-specguard && cargo build --release --locked
RUN cd /tools/rattlekit && cargo build --release --locked -p rattle-lint

COPY inside.py /inside.py
RUN useradd --no-create-home runner
USER runner
ENTRYPOINT ["python3", "/inside.py"]
