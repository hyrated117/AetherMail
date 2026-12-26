# Public Review Publication Runbook

Status: **Draft runbook only. Nothing is published. No decision or approval is
recorded here.**

Date: 2026-12-17

Use this runbook to publish the two prepared public review requests and to
record real review answers. Do not publish either request until every
prerequisite is met.

The two requests are:

- [Sync layer design public review request](superpowers/reviews/2026-12-17-sync-layer-public-review-request.md):
  four questions on the proposed `sync/` layer.
- [Open-source component public review request](superpowers/reviews/2026-12-17-open-source-component-public-review-request.md):
  eight questions on the seven undecided components.

Both requests are prepared and not published. This workspace has no remote
configured. Both records state that slice 3 entry gates stay open and that all
seven components remain undecided.

## Prerequisites

- A public repository remote or public review channel exists and the project
  controls it. Follow [GOVERNANCE.md](../GOVERNANCE.md).
- The Project Owner or a maintainer confirms that the request text matches the
  current source note and that every link resolves.
- A public place for comments and answers is chosen for each request. Record
  the exact URL in the request and in its public review record.
- The request still names no reviewer and commits no reviewer to take part.
- The hard preconditions in each request still apply. Encrypted local storage
  exists and is verified on Linux and native macOS and Windows CI. Real
  mailbox accounts, tokens and messages stay blocked until the open slice 3
  entry gates close and the slice 3 plan is approved. Keep all existing gate
  records and open status unchanged.
- Security reports do not go in the public thread. Send them through the
  private process in [SECURITY.md](../SECURITY.md).
- No personal data, private mailbox data or secrets are posted.

## Owner input needed before publication

These fields stay blank until the Project Owner gives the answer. This
runbook does not choose a host or publish anything.

- Public host or review channel URL for each request:
  ____________________________________________________________
- Who posts each request:
  ____________________________________________________________
- Public review record path chosen for each request:
  ____________________________________________________________
- Date the prerequisites above were confirmed, and by whom:
  ____________________________________________________________

At the check on 2026-12-17, no remote is configured and no public host is
chosen. Both requests stay prepared and not published.

## Publish the requests

1. Post the full text of each prepared request in its chosen public channel.
2. Add the public thread URL to the request's status line and change only the
   preparation status to "Published for public review. No approval recorded."
   Keep the questions and scope unchanged.
3. Open one public review record for each request. Use new dated files under
   `docs/superpowers/reviews/`, linked from the request and the
   [review status index](review-status.md).
4. Put a link to the public thread at the top of each review record.
5. Do not add reviewer names, dates or outcomes before a real reviewer
   answers.

## Where answers go

- Public comments and answers go in the public thread for that request.
- The public review record holds the final answers and links to the comments.
  Do not paste answers into the prepared request file.
- For the sync request, record answers to its four numbered questions and any
  extra risk, boundary or test case.
- For the open-source request, copy its eight-question answer template into
  the public review record and fill it only with a real reviewer's answer.
- Record each reviewer's public name or handle, date and relevant experience.
  Leave fields blank when an answer is missing. Do not guess or invent an
  answer.
- If a reviewer asks to stay anonymous, record the public comment link and say
  how the project confirmed the review without naming private details.

## Record a real outcome

Follow the [review outcome recording guide](review-outcome-guide.md) and the
[blank sign-off template](review-outcome-sign-off-template.md). Public
comments are input for the review. They do not approve a note or decide a
question.

1. Collect the real reviewer answers. Link them from the public review record.
2. For the sync request, record the architecture review under
   [GOVERNANCE.md](../GOVERNANCE.md). The Project Owner records the final
   decision in a dated record and links the evidence. If the note is approved,
   a separate approved architecture change updates
   [docs/architecture/overview.md](architecture/overview.md). Any code still
   needs its own approved plan and must pass every gate that applies.
3. For the open-source request, record the public review comments and the
   legal and open-source review findings. The Project Owner records the final
   decision under [GOVERNANCE.md](../GOVERNANCE.md). If the decision changes
   component terms, update the decision note, roadmap and constitution
   together.
4. Use the sign-off template fields: reviewer name, role, date, scope or
   version, evidence link, outcome and any conditions. Keep an item open while
   any condition or required evidence is missing.
5. Update the source record, the public review record, the
   [review status index](review-status.md) and related draft notes only to
   match the recorded outcome. Commit with DCO sign-off under
   [CONTRIBUTING.md](../CONTRIBUTING.md).
6. If a reviewer rejects an item or asks for changes, record that outcome and
   revise the draft or record the rejection. Do not record an approval that no
   reviewer gave.

This runbook approves nothing and closes no gate. All seven components stay
undecided and the sync note stays unapproved until real review records exist.
