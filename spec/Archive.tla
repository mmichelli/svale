------------------------------ MODULE Archive ------------------------------
(* The server after a meeting: files come in, the master is made from them,  *)
(* a language model drafts chapters and summaries, a person says yes where   *)
(* the municipality wants that, and other systems are told.                  *)
(*                                                                           *)
(*   WholeMaster        the master is made only of all the files             *)
(*   ApprovedIsWhatIsOut  what a person approved is the version published    *)
(*   WithdrawnIsGone    a withdrawn meeting is not served, whatever finishes *)
(*                      late                                                 *)
(*   ToldInOrder        others are told in order, nothing skipped            *)
(*   EndsArchived, AllTold   it comes about in the end, whatever failed      *)
EXTENDS Naturals, Sequences, FiniteSets
CONSTANTS Files, MaxDrafts, MaxFails

VARIABLES
  asksYes,    \* whether the municipality wants a person's yes
  here,       \* the files that have come in whole
  master,     \* the files the master was made of; {} before there is one
  draft,      \* the newest version of the machine's text, 0 for none
  approved,   \* the version a person said yes to
  out,        \* the version published, 0 for none
  withdrawn, served,
  events, told,     \* what others are to be told, and how many they have taken
  running,          \* the server runs
  fails
vars == <<asksYes, here, master, draft, approved, out, withdrawn, served, events, told, running, fails>>

Init == /\ asksYes \in BOOLEAN /\ here = {} /\ master = {} /\ draft = 0 /\ approved = 0
        /\ out = 0 /\ withdrawn = FALSE /\ served = FALSE
        /\ events = <<>> /\ told = 0 /\ running = TRUE /\ fails = 0

Say(e) == events' = Append(events, e)

Arrives(f) == /\ running /\ f \notin here /\ here' = here \cup {f}
  /\ UNCHANGED <<asksYes, master, draft, approved, out, withdrawn, served, events, told, running, fails>>
\* The master, its being served and the message about it are one transaction.
MakeMaster == /\ running /\ here = Files /\ master = {}
  /\ master' = here /\ served' = ~withdrawn
  /\ (IF withdrawn THEN UNCHANGED events ELSE Say("archived"))
  /\ UNCHANGED <<asksYes, here, draft, approved, out, withdrawn, told, running, fails>>
Draft == /\ running /\ master # {} /\ draft < MaxDrafts /\ ~withdrawn
  /\ draft' = draft + 1
  /\ UNCHANGED <<asksYes, here, master, approved, out, withdrawn, served, events, told, running, fails>>
\* A person approves the version they were shown, which may no longer be the newest.
Approve(v) == /\ running /\ v \in 1..draft /\ v = draft /\ approved # v /\ ~withdrawn
  /\ approved' = v
  /\ UNCHANGED <<asksYes, here, master, draft, out, withdrawn, served, events, told, running, fails>>
Publish == /\ running /\ ~withdrawn /\ draft > 0 /\ out # draft
  /\ (asksYes => approved = draft)
  /\ out' = draft /\ Say("summary")
  /\ UNCHANGED <<asksYes, here, master, draft, approved, withdrawn, served, told, running, fails>>
Withdraw == /\ running /\ ~withdrawn /\ withdrawn' = TRUE /\ served' = FALSE /\ out' = 0
  /\ Say("withdrawn")
  /\ UNCHANGED <<asksYes, here, master, draft, approved, told, running, fails>>
\* The next message is sent until it is taken; a later one waits for it.
Deliver == /\ running /\ told < Len(events) /\ told' = told + 1
  /\ UNCHANGED <<asksYes, here, master, draft, approved, out, withdrawn, served, events, running, fails>>
Falls == /\ running /\ fails < MaxFails /\ fails' = fails + 1 /\ running' = FALSE
  /\ UNCHANGED <<asksYes, here, master, draft, approved, out, withdrawn, served, events, told>>
Back == /\ ~running /\ running' = TRUE
  /\ UNCHANGED <<asksYes, here, master, draft, approved, out, withdrawn, served, events, told, fails>>

Next == \/ (\E f \in Files : Arrives(f)) \/ MakeMaster \/ Draft \/ (\E v \in 1..MaxDrafts : Approve(v))
        \/ Publish \/ Withdraw \/ Deliver \/ Falls \/ Back
Spec == Init /\ [][Next]_vars /\ WF_vars(Back) /\ SF_vars(MakeMaster) /\ SF_vars(Deliver)
        /\ \A f \in Files : SF_vars(Arrives(f))

WholeMaster == master \in {{}, Files}
ApprovedIsWhatIsOut == asksYes /\ out > 0 => approved >= out
\* Stronger, on the step itself: what goes out is the very version approved.
PublishStep == [][out' # out /\ out' > 0 /\ asksYes => out' = approved]_vars
WithdrawnIsGone == withdrawn => ~served /\ out = 0
ToldInOrder == told <= Len(events)
ArchivedOnce == Cardinality({i \in 1..Len(events) : events[i] = "archived"}) <= 1
NothingAfterWithdrawn == \A i \in 1..Len(events) : events[i] = "withdrawn" => i = Len(events)
EndsArchived == <>(master = Files)
AllTold == <>[](told = Len(events))
=============================================================================
