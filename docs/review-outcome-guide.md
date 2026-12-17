# Review Outcome Recording Guide

Status: **Guide only. No decision or approval is recorded here.**

Date: 2026-12-17

This guide explains how to record a real review outcome under
[GOVERNANCE.md](../GOVERNANCE.md). Use it with the
[blank sign-off template](review-outcome-sign-off-template.md). The
[review status index](review-status.md) links the current open items and
records.

## Before you record anything

A review outcome needs a real reviewer, a real date and real evidence. Do not
fill a sign-off until the reviewer has answered in a review channel or record.
A draft note, a prepared request, a checklist, a blank template or a comment
without a clear answer is not a review outcome.

Do not invent a reviewer name, a date, a quote or a link. If the reviewer has
not answered, leave the fields blank and keep the item open.

Use the person's public name or public handle and state their role. Common
roles are legal reviewer, maintainer reviewer and Project Owner. A security
report stays private until the fix and disclosure plan are ready. Follow
[SECURITY.md](../SECURITY.md) for security reports.

## Required fields

Every sign-off record must include these fields:

- **Reviewer name:** the person who gave the answer, with their public handle
  if they use one.
- **Reviewer role:** why this person can review the item, such as legal
  reviewer, maintainer reviewer or Project Owner.
- **Date:** the date the reviewer gave the answer, in `YYYY-MM-DD` form.
- **Scope:** the exact document, decision item or gate, and the version or
  commit the reviewer saw.
- **Evidence:** where the answer and supporting facts are recorded. Use a link
  to the review comment, issue, pull request, signed reply or test output.
- **Outcome:** what the reviewer decided, in their own words. Record approval,
  approval with conditions, a request for changes, rejection or no decision.
- **Conditions or follow-up evidence:** any condition the reviewer set. List
  each condition and the evidence still needed.

If the answer is not clear, ask the reviewer to state it. Do not turn a vague
reply into an approval.

## How to record a real review outcome

1. Open the source record and find the exact item, gate or decision that was
   reviewed. Note its current status and version.
2. Collect the reviewer's answer from the review channel. Keep a link to it.
3. Copy the [blank sign-off template](review-outcome-sign-off-template.md) into
   the source record, or into a new dated record linked from it.
4. Fill the reviewer name, role, date, scope, evidence and outcome. Quote the
   reviewer only when the quote is exact.
5. If the outcome has conditions, list each condition. Keep the item open
   until the source record holds evidence that every condition is met.
6. Update the source status line and any checklist box only when the written
   criteria and evidence are met. Link the sign-off record by file and
   section. Do not change other item statuses or check unrelated boxes.
7. Update the [review status index](review-status.md) and related draft notes
   only to match the recorded facts. Check that all links still resolve.
8. Check that the sign-off has no blank required field. Then commit the
   change with DCO sign-off under [CONTRIBUTING.md](../CONTRIBUTING.md).

## Special rules

- A public review request asks for comments. Comments alone do not approve a
  design note or a decision. Record the Project Owner decision under
  [GOVERNANCE.md](../GOVERNANCE.md) when it exists.
- Licence and legal decisions need the legal review and the maintainer review
  named in the source record. Do not merge two roles into one sign-off unless
  the same person holds both roles and the record says so.
- Architecture, security, licence and governance changes need the Project
  Owner's final decision. A maintainer recommendation is not that decision.
- If a reviewer rejects an item or asks for changes, record that outcome.
  Revise the draft or record the rejection. Do not mark the item approved.
- If the evidence is private, say where it is held and why it is not public.
  Do not put private details in the public record.
- One sign-off covers one clear scope. Use a new sign-off if the document,
  version or question changes.

This guide records no decision and approves no gate. All open items stay open
until a source record holds a real sign-off with names, dates, evidence and
outcomes.
