# Governance

## Model

AetherMail AI uses a **Benevolent Dictator For Life (BDFL)** model during its early stage. The model is simple on purpose: one accountable owner, a small group of trusted maintainers, and a public process for decisions.

The founder and current Project Owner is the person who holds the repository and brand. The handle in `.github/CODEOWNERS` identifies the current Project Owner.

## Roles

### Project Owner (BDFL)

The Project Owner:

- keeps copyright in the original project work they created;
- owns the AetherMail AI name and logo;
- has the final decision on architecture, releases, security response and governance;
- appoints and removes maintainers;
- may delegate merge access and other duties.

The Project Owner does not own copyright in other people's contributions. See "Copyright and licence" below.

### Maintainers

Maintainers are contributors invited by the Project Owner. They review and merge changes in the areas they are trusted with. Maintainer status is based on sustained, careful work. A maintainer can step down at any time.

### Contributors

Anyone who submits a contribution under the Developer Certificate of Origin is a contributor. Contributors do not need a CLA.

## Decisions

- **Small changes:** discuss in a pull request. A maintainer can merge when review is complete and checks pass.
- **Architecture, security, licence or governance changes:** open a public design note or issue first. The Project Owner makes the final call after review. The v1.0 architecture is frozen; changing a layer boundary or a mandatory control needs a documented design note and approval.
- **Security reports:** stay private until a fix and disclosure plan are ready. Follow [SECURITY.md](SECURITY.md).
- **Urgent fixes:** the Project Owner or a maintainer may act quickly to contain a security problem, then document the change in public when it is safe.

## Review records

Open gates, design notes and licence decisions need a written record after a real review. Follow the [review outcome recording guide](docs/review-outcome-guide.md) and use the [blank sign-off template](docs/review-outcome-sign-off-template.md). A draft, a request or a comment is not an approval. Fill a sign-off only after a review, with reviewer name, date, evidence and outcome. The [review status index](docs/review-status.md) links current open items and records.

## Copyright and licence

- Contributors keep copyright in their own contributions and license them under Apache-2.0.
- The Project Owner keeps copyright in the original work they created.
- The DCO records the right to contribute. It is not a copyright assignment and not a CLA.
- Because the project uses the DCO without a CLA, the project cannot relicense existing contributions under different terms without permission from the relevant copyright holders.
- A future CLA or copyright assignment would apply only to future contributions unless existing contributors separately agree.

## Brand and trademarks

The AetherMail AI name and logo are owned by the Project Owner and are separate from the code licence. Apache-2.0 does not grant trademark rights. See [TRADEMARKS.md](TRADEMARKS.md).

## Changes and succession

The Project Owner may update this document in public. The Project Owner may name a successor in writing. A successor takes over the governance role, but ownership of the brand transfers only by a separate written agreement.
