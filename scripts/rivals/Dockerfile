# The tools that compare.py runs. Building needs the network. Running has none.
#
# Each is fixed to a commit, so a later change to its code can't reach you.
ARG BASE=ubuntu:24.04
FROM ${BASE}

RUN apt-get update && apt-get install -y --no-install-recommends \
      ca-certificates cargo-1.89 gcc git libc6-dev make nodejs python3 && rm -rf /var/lib/apt/lists/*

ENV PATH=/usr/lib/rust-1.89/bin:$PATH

RUN set -eu; mkdir /tools; cd /tools; \
    get() { git init -q "$1"; git -C "$1" fetch -q --depth 1 "https://github.com/$2" "$3"; git -C "$1" checkout -q FETCH_HEAD; }; \
    get rattle-lens Aschere1/rattle-lens 9bc1a5b37d8b837250334882b31b71074a9966d1; \
    get rattle-assure EuanSmith2/rattle-assure 2d72588a682f7a4253bef6eb71efedf4ab620a66; \
    get rattle-audit dhruvildarji/rattle-audit 4306e18bbd37bfb8b3f653facd9526126a10e77d; \
    get rattle-specguard DevModee/rattle-specguard d585cda62c8536f6a92def548880442794efaa92; \
    get rattlekit ohernandezdev/rattlekit 0b2aad46ce55fd175fe705db236d9339a30795b7; \
    get codeql-rattle flisk-sh/codeql-rattle 0c4402397e8ed0495f8ac41a80506916f012f191; \
    get charmer Tracework1/Charmer a61e0b97eb8372faa3909a24198ba7b12ac36d50; \
    get rattle-warden davesanvil/rattle-warden 82d2f07f07330d490b38d936411bd6a6456687fe; \
    get rattle-diff MacHatter1/rattle-diff c6c2f359d8ae45e2239a5cb31ac986466fabf303; \
    get proofread web3wikis/proofread 0447898a5794d46c4b7423a389434bc2f41f7750; \
    get rattlegate seb4ez/rattlegate b449d3b508040a602c1587dfdd33e3f289366af6; \
    get contract-diff rattle-stack/contract-diff 12bcd63246fc2035596343f682f175c1ab206a43; \
    get rattle-cover shbhmrzd/rattle-cover 72df4fb04ea932558e6858a3386af23e9a29d059; \
    get SpecGuard ozayyyy/SpecGuard 253c476add5e93a3571e1274573f86c1b48afb34

COPY rattle-guard /tools/rattle-guard
RUN cd /tools/rattle-guard && cargo build --release --locked
RUN cd /tools/rattle-specguard && cargo build --release --locked
RUN cd /tools/rattlekit && cargo build --release --locked -p rattle-lint
RUN cd /tools/rattle-cover && cargo build --release --locked
RUN cd /tools/rattlegate && make rattlegate

COPY inside.py /inside.py
RUN useradd --no-create-home runner
USER runner
ENTRYPOINT ["python3", "/inside.py"]
