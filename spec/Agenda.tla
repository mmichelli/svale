------------------------------ MODULE Agenda ------------------------------
(* The agenda: moved by a clerk and by outside systems at the same moment,   *)
(* and changed by the chamber until the meeting is over, then by the         *)
(* municipality on the server.  The line between the two can lose anything.  *)
(*                                                                           *)
(*   OneStepEach      two that press "next" at once from the same item move  *)
(*                    it one step, not two                                   *)
(*   ClosedIsStill    only the clerk moves it in a closed session            *)
(*   ClerkHasTheLast  what the municipality has changed on the server is     *)
(*                    never overwritten by the chamber                       *)
(*   Agree            in the end both sides have the chamber's last agenda,  *)
(*                    unless the municipality has changed it                 *)
EXTENDS Naturals, Sequences

CONSTANTS Items, MaxEdits

VARIABLES
  item,    \* the item the meeting is on; 0 for none
  pressed, \* what each has seen when pressing "next", or none
  moves,   \* how often the meeting moved for one who had seen each item
  state,   \* "open", "closed" or "ended"
  ours,    \* the chamber's agenda, as a number
  theirs,  \* the server's
  own,     \* whether the municipality has changed it there
  mine,    \* what the municipality made it
  line,    \* agendas on their way to the server
  net, edits, stray
vars == <<item, pressed, moves, state, ours, theirs, own, mine, line, net, edits, stray>>
Who == {"clerk", "outside"}
None == 99

Init == /\ item = 0 /\ pressed = [w \in Who |-> None] /\ moves = [i \in 0..Items |-> 0]
        /\ state = "open" /\ ours = 0 /\ theirs = 0 /\ own = FALSE /\ mine = 0 /\ line = <<>>
        /\ net = TRUE /\ edits = 0 /\ stray = FALSE

Press(w) == /\ pressed[w] = None /\ item < Items /\ pressed' = [pressed EXCEPT ![w] = item]
            /\ UNCHANGED <<item, moves, state, ours, theirs, own, mine, line, net, edits, stray>>
(* The station takes one at a time, and only from the item that was seen. *)
Takes(w) ==
  /\ pressed[w] # None /\ pressed' = [pressed EXCEPT ![w] = None]
  /\ IF /\ state # "ended" /\ (state = "closed" => w = "clerk") /\ pressed[w] = item
       THEN /\ item' = item + 1 /\ moves' = [moves EXCEPT ![pressed[w]] = @ + 1]
            /\ stray' = (stray \/ (state = "closed" /\ w # "clerk"))
       ELSE UNCHANGED <<item, moves, stray>>
  /\ UNCHANGED <<state, ours, theirs, own, mine, line, net, edits>>

Turns(s) == /\ state # "ended" /\ state # s /\ state' = s
            /\ UNCHANGED <<item, pressed, moves, ours, theirs, own, mine, line, net, edits, stray>>

(* The chamber changes its agenda while the meeting lasts. *)
Chamber == /\ state # "ended" /\ edits < MaxEdits /\ edits' = edits + 1 /\ ours' = edits + 1
           /\ UNCHANGED <<item, pressed, moves, state, theirs, own, mine, line, net, stray>>
Send == /\ net /\ Len(line) < 2 /\ line' = Append(line, [agenda |-> ours, state |-> state])
        /\ UNCHANGED <<item, pressed, moves, state, ours, theirs, own, mine, net, edits, stray>>
Arrives == /\ line # <<>> /\ line' = Tail(line)
           /\ theirs' = IF own THEN theirs ELSE Head(line).agenda
           /\ UNCHANGED <<item, pressed, moves, state, ours, own, mine, net, edits, stray>>
NetFalls == /\ net /\ net' = FALSE /\ line' = <<>>
            /\ UNCHANGED <<item, pressed, moves, state, ours, theirs, own, mine, edits, stray>>
NetBack == /\ ~net /\ net' = TRUE
           /\ UNCHANGED <<item, pressed, moves, state, ours, theirs, own, mine, line, edits, stray>>
(* The municipality, once the server knows that the meeting is over. *)
Municipality == /\ state = "ended" /\ edits < MaxEdits /\ edits' = edits + 1
                /\ theirs' = 10 + edits /\ mine' = 10 + edits /\ own' = TRUE
                /\ UNCHANGED <<item, pressed, moves, state, ours, line, net, stray>>

Next == \/ \E w \in Who : Press(w) \/ Takes(w)
        \/ \E s \in {"open", "closed", "ended"} : Turns(s)
        \/ Chamber \/ Send \/ Arrives \/ NetFalls \/ NetBack \/ Municipality
Spec == Init /\ [][Next]_vars /\ WF_vars(NetBack) /\ SF_vars(Send) /\ SF_vars(Arrives)

OneStepEach == \A i \in 0..Items : moves[i] <= 1
ClosedIsStill == ~stray
ClerkHasTheLast == own => theirs = mine
Agree == <>[](own \/ theirs = ours) \/ []<>(~net)
=============================================================================
