---
name: yaai-mail
description: Read a task inbox, route dependencies and ownership conflicts, or acknowledge a decision across sessions.
---

# Route task mail

1. Read `.agents/state/mail/<T-NNN or orchestrator>.md` before each attempt and on notification. Match outstanding requests to dated replies.
2. Append a new section to the recipient's file. Keep earlier entries intact. Serialize writes through the orchestrator if the file is shared or outside your scope.

   ```markdown
   ## YYYY-MM-DD role T-NNN -> T-MMM: subject

   Finding or request and its effect on the recipient.
   Source file, section, task ID or run evidence.
   Required action and any dependency that must wait.
   ```

3. Send dependencies directly to the affected ID. Send assignment conflicts, scope changes, escalation and owner questions to orchestrator. Pause overlapping edits until ownership is settled.
4. Acknowledge actionable messages by appending a reply referencing the original date and subject. Record the action, decision or deferral and notify the sender. The orchestrator routes follow-ups, updates affected tasks and progress, then checks for unanswered requests.
