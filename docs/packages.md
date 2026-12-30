# Publishing the npm and Python packages

For the maintainer. A release makes the packages and tries them, and attaches them to the release. The workflow **Publish packages** then puts them on npm and PyPI. Neither needs a token in this repository, because both sites check which workflow is asking.

## Once

**On GitHub**, in the repository's **Settings | Environments**, make one named `packages`, and allow only the branch `main` to use it.

**On PyPI**, make an account with two-factor authentication. Under **Your account | Publishing**, add a pending publisher for GitHub:

| Field | Value |
| :--- | :--- |
| PyPI project name | `rattle-guard` |
| Owner | `ProofGap` |
| Repository name | `rattle-guard` |
| Workflow name | `publish-packages.yml` |
| Environment name | `packages` |

**On npm**, a package has to exist before it can trust a workflow, so the first version goes up by hand. Make an account with two-factor authentication, download `rattle-guard-VERSION.tgz` from the release, and run:

```sh
npm login
npm publish rattle-guard-VERSION.tgz --access public
```

Then, on the package's **Settings** page, add GitHub Actions as a trusted publisher, with the same owner, repository, workflow and environment as above. Set publishing access to require two-factor authentication and disallow tokens.

**The Docker image** is on GitHub's own registry and needs no account. If it isn't public after its first release, open it under **Packages** on your GitHub profile, and in **Package settings** change its visibility to public.

## For each release

Once the **Release** workflow is green, open **Actions | Publish packages**, choose **Run workflow** on `main`, and pick where. A version can't be published twice on either site, so if one of them fails, run it again for that one only.
