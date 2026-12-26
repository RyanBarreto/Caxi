# Free code signing and SmartScreen: assessment for Caxi

Status: **not signed yet.** Nothing in this document has been applied for or
tested. Only free options were considered, as required.

## What a signature does and does not do

- A valid Authenticode signature makes the publisher name appear instead of
  "Unknown publisher" and lets users check the file was not modified after
  signing.
- It does **not** by itself remove the SmartScreen "Windows protected your PC"
  screen. SmartScreen also uses *reputation*, which builds as many users run
  the same signed file or certificate without problems. A new, unsigned file
  has none; a newly signed one may still show the warning for a while.
- It does **not** make antivirus detections go away. Those are separate.

## Options

| Option | Cost | Fit for Caxi |
|---|---|---|
| **SignPath Foundation** (free for open source) | Free | **Recommended path.** See below. |
| **Microsoft Store (MSIX)**: Microsoft re-signs the package | Free (individual registration is free) | Possible, but only for a packaged variant; see `docs/msix-feasibility.md`. The portable `.exe` stays unsigned. |
| Self-signed certificate | Free | **Rejected** as a solution: Windows does not trust it, so SmartScreen is unchanged. |
| Paid OV/EV certificates, Azure Artifact Signing | Paid | Excluded by the project's constraints. |

## SignPath Foundation

The conditions below come from SignPath Foundation's published terms
(signpath.org/terms), as read on the date of this release. A third party
reading in November 2026 noted that page is marked as a draft, so confirm the
current text before applying.

| Requirement | Caxi today |
|---|---|
| OSI-approved license, no commercial dual-licensing, no proprietary components | MIT, no proprietary code: **met** |
| Sign only your own project; the signing team must own the repository | Met by the repository owner |
| Already released in the form to be signed, actively maintained, functionality documented | Releases exist; README documents behavior: **met** |
| Built from source by an automated, verifiable CI build | `release.yml` on GitHub-hosted runners: **met in 2.0.4** (untested until the first tag) |
| Every signing request approved manually | A process step for the maintainer |
| A "Code signing policy" on the project homepage with the attribution *"Free code signing provided by SignPath.io, certificate by SignPath Foundation"*, roles and a privacy statement | **To do** after approval (see below) |
| MFA on the repository accounts | **Maintainer to confirm** |
| Executables need a "certain verifiable reputation" (no thresholds published) | **Uncertain**: a young pre-alpha project may be questioned. Not controllable by code changes. |

Trade-offs to accept: the certificate publisher is **SignPath Foundation**, not
the author's name; the Foundation can set technical constraints and suspend
signing if rules are violated; and SmartScreen reputation still has to build.

### Steps for the maintainer

1. Make sure MFA is on for the GitHub account and the repository is public.
2. Publish a release built by `release.yml` and keep the README's
   "Security and privacy" section current.
3. Apply at signpath.org (open-source program). Wait for the decision.
4. If approved: add the signing-policy section to the README with the
   required attribution, create the SignPath project, install the SignPath
   GitHub App, and add a signing step to `release.yml` *between* the build and
   the attestation, so the **signed** file is the one that is hashed and
   attested. Keep manual approval on.
5. Verify the signature after signing (`Get-AuthenticodeSignature`) before
   publishing the release.

Until then, release notes and the README must keep saying the file is not
signed.
