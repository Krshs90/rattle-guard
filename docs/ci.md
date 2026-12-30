# On other CI services

On GitHub, use [the Action](guide.md#github-action). `rattle-guard init` sets it up.

Everywhere else, the image `ghcr.io/proofgap/rattle-guard` has the program and `git`, for x86-64 and ARM Linux. It makes no network calls. These check a merge or pull request for what it adds or weakens, and the main branch as a whole.

We ran each command here in the image's setup, but not on every service. If one doesn't work for you, please [say so](https://github.com/ProofGap/rattle-guard/issues).

## GitLab

Findings show up on the changed lines of a merge request.

```yaml
rattle-guard:
  image:
    name: ghcr.io/proofgap/rattle-guard:0.16.0
    entrypoint: [""]
  variables:
    GIT_DEPTH: "0"
  rules:
    - if: $CI_PIPELINE_SOURCE == "merge_request_event"
    - if: $CI_COMMIT_BRANCH == $CI_DEFAULT_BRANCH
  script:
    - |
      if [ -n "$CI_MERGE_REQUEST_DIFF_BASE_SHA" ]; then
        set -- --diff "$CI_MERGE_REQUEST_DIFF_BASE_SHA" --new-only
      else
        set --
      fi
      rattle-guard scan . "$@" --format gitlab > rattle-guard.json
      rattle-guard scan . "$@" --fail-on high
  artifacts:
    when: always
    reports:
      codequality: rattle-guard.json
```

## CircleCI

```yaml
version: 2.1
jobs:
  rattle-guard:
    docker:
      - image: ghcr.io/proofgap/rattle-guard:0.16.0
    steps:
      - checkout
      - run: rattle-guard scan . --diff origin/main --new-only --fail-on high
workflows:
  check:
    jobs:
      - rattle-guard
```

## Azure Pipelines

```yaml
trigger: [main]
pr: [main]
pool:
  vmImage: ubuntu-latest
steps:
  - checkout: self
    fetchDepth: 0
  - script: >
      docker run --rm -v "$(Build.SourcesDirectory):/work" ghcr.io/proofgap/rattle-guard:0.16.0
      scan . --diff origin/main --new-only --fail-on high
    displayName: rattle-guard
```

## Bitbucket Pipelines

```yaml
clone:
  depth: full
pipelines:
  pull-requests:
    "**":
      - step:
          name: rattle-guard
          image: ghcr.io/proofgap/rattle-guard:0.16.0
          script:
            - git fetch origin "$BITBUCKET_PR_DESTINATION_BRANCH"
            - rattle-guard scan . --diff FETCH_HEAD --new-only --fail-on high
```

## Buildkite

```yaml
steps:
  - label: rattle-guard
    command: >
      docker run --rm -v "$$PWD:/work" ghcr.io/proofgap/rattle-guard:0.16.0
      scan . --diff origin/main --new-only --fail-on high
```

## Jenkins

```groovy
pipeline {
  agent any
  stages {
    stage('rattle-guard') {
      steps {
        sh 'docker run --rm -v "$PWD:/work" ghcr.io/proofgap/rattle-guard:0.16.0 scan . --diff origin/main --new-only --fail-on high'
      }
    }
  }
}
```

## Without Docker

`npx rattle-guard scan .` and `uvx rattle-guard scan .` work on Linux, macOS and Windows, with Node.js or [uv](https://docs.astral.sh/uv/).

## Start with a project that has findings

Save what is there today, so that only new findings fail:

```sh
rattle-guard scan . --write-baseline rattle-guard.baseline
rattle-guard scan . --baseline rattle-guard.baseline --fail-on high
```
