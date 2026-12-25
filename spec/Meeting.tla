------------------------------ MODULE Meeting ------------------------------
(* The chamber: what the clerk asks for, what the station tells the media    *)
(* helper, and what then leaves the room.  The station, the helpers and the  *)
(* network can each fail at any step.                                        *)
(*                                                                           *)
(* The promises, by the names they have below:                               *)
(*   ClosedStaysInTheRoom  nothing from a closed session is sent, recorded   *)
(*                         or heard by the speech engine                     *)
(*   OnAirOnlyByTheClerk   only the clerk puts the room on air: not the API, *)
(*                         not an assistant, not a computer that restarted   *)
(*   LookIsBeforeTheMeeting  the clerk is shown the room only before the    *)
(*                         meeting, never during a closed session            *)
(*   DroppedIsEmpty        a meeting that is dropped before it began has    *)
(*                         left nothing behind, here or elsewhere            *)
(*   PracticeStaysHere     nothing of a practice leaves the building         *)
(*   ShownIsTrue           the window says "closed" only once it is          *)
(*   OneFileAtATime        a recording that was begun is closed or cut       *)
(*   NothingLostUnsent     a file is cleared only when the server has it     *)
(*   NoWordsFromNothing    no caption without speech behind it               *)
(*   Settles, AllSent, AllAnswered   what is asked for comes about in the    *)
(*                         end, whatever failed on the way                   *)
EXTENDS Naturals, Sequences, FiniteSets

CONSTANTS MaxAsks, MaxFails, MaxFiles, MaxSpoken

VARIABLES
  want,     \* what was last asked for; on disk before anything is told
  shown,    \* what the window says: a state, or "changing"
  n,        \* the number of the newest command
  cmds,     \* commands on their way to the media helper, oldest first
  acks,     \* its answers on their way back
  up,       \* whether the media helper runs
  mode,     \* what it does: "off", "live", "slate" or "shut"
  private,  \* whether the room holds a closed session
  yes,      \* whether the clerk's word to go on air still stands
  offer,    \* an outside system has asked to go on air; the clerk has not answered
  net,      \* whether the server can be reached
  sent,     \* the kinds of picture and sound that have left the building
  heard,    \* the kinds the speech engine was given
  files,    \* the recordings: how each stands, what is in it, sent, cleared
  spoken, answered, lines,   \* pieces of speech, those answered, and captions
  asks, fails,
  practice, \* whether this is a practice; it never changes
  look,     \* the media helper shows the clerk the room before the meeting
  seen      \* the kinds the clerk was shown that way
vars == <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent,
          heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>

States == {"Idle", "Active", "Recess", "Closed", "Ended"}
ModeOf(s) == CASE s = "Active" -> "live" [] s = "Recess" -> "slate" [] OTHER -> "shut"
Records(m) == m \in {"live", "slate"}

(* From where each state may be asked for. *)
May(from, to) ==
  CASE from = "Idle"   -> to \in {"Active", "Closed", "Ended"}
    [] from = "Active" -> to \in {"Recess", "Closed", "Ended"}
    [] from = "Recess" -> to \in {"Active", "Closed", "Ended"}
    [] from = "Closed" -> to \in {"Active", "Recess", "Ended"}
    [] OTHER -> FALSE

Init ==
  /\ want = "Idle" /\ shown = "Idle" /\ n = 0 /\ cmds = <<>> /\ acks = <<>>
  /\ up = TRUE /\ mode = "shut" /\ private = FALSE /\ yes = FALSE /\ offer = FALSE
  /\ net = TRUE /\ sent = {} /\ heard = {} /\ files = <<>>
  /\ spoken = 0 /\ answered = 0 /\ lines = 0 /\ asks = 0 /\ fails = 0
  /\ practice \in BOOLEAN /\ look = FALSE /\ seen = {}

(* ---- asking ---- *)
Tell(s) == /\ n' = n + 1
           /\ cmds' = Append(cmds, [n |-> n + 1, mode |-> ModeOf(s), look |-> FALSE])
           /\ want' = s /\ shown' = "changing"
(* What is asked always counts.  While the media helper is away nobody can  *)
(* be told, and it is told what is wanted by then when it is back.          *)
Asked(s) == IF up THEN Tell(s) ELSE want' = s /\ UNCHANGED <<shown, n, cmds>>

ClerkAsks(s) ==
  /\ asks < MaxAsks /\ asks' = asks + 1
  /\ May(want, s)
  /\ Asked(s)
  /\ yes' = (s = "Active")
  \* The clerk asks to leave a closed session when the room is open again.
  /\ private' = FALSE
  /\ offer' = FALSE
  /\ UNCHANGED <<acks, up, mode, net, sent, heard, files, spoken, answered, lines, fails, practice, look, seen>>

(* An outside system or an assistant: it may take the room off air, and end  *)
(* a meeting that is not closed.  Going on air it can only offer.            *)
OtherAsks(s) ==
  /\ asks < MaxAsks /\ asks' = asks + 1
  /\ net
  /\ IF s = "Active"
       THEN /\ May(want, s) /\ offer' = TRUE
            /\ UNCHANGED <<want, shown, n, cmds, yes>>
       ELSE /\ want \in {"Active", "Recess"} /\ s \in {"Recess", "Ended"} /\ May(want, s)
            /\ Asked(s) /\ yes' = FALSE /\ offer' = FALSE
  /\ UNCHANGED <<acks, up, mode, private, net, sent, heard, files, spoken, answered, lines, fails, practice, look, seen>>

(* The people in the room begin a closed session once the window says so.    *)
RoomCloses ==
  /\ shown = "Closed" /\ ~private /\ private' = TRUE
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>

(* ---- the media helper ---- *)
Last == Len(files)
Shut(how) == [files EXCEPT ![Last].is = how]
IsOpen == Last > 0 /\ files[Last].is = "open"
New == [is |-> "open", has |-> {}, there |-> FALSE, gone |-> FALSE]

MediaDoes ==
  /\ up /\ cmds # <<>> /\ ~Head(cmds).look
  /\ look' = FALSE
  /\ LET c == Head(cmds) IN
       /\ (Records(c.mode) /\ ~IsOpen) => Last < MaxFiles
       /\ mode' = c.mode
       /\ acks' = Append(acks, c.n)
       /\ files' = IF Records(c.mode) /\ ~IsOpen THEN Append(files, New)
                   ELSE IF ~Records(c.mode) /\ IsOpen THEN Shut("closed") ELSE files
  /\ cmds' = Tail(cmds)
  /\ UNCHANGED <<want, shown, n, up, private, yes, offer, net, sent, heard, spoken, answered, lines, asks, fails, practice, seen>>

(* Asked for by the station once it knows that the meeting has not begun.    *)
AskLook ==
  /\ up /\ shown = "Idle" /\ ~look /\ ~(\E i \in 1..Len(cmds) : cmds[i].look)
  /\ cmds' = Append(cmds, [n |-> n, mode |-> "shut", look |-> TRUE])
  /\ UNCHANGED <<want, shown, n, acks, up, mode, private, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>
MediaLooks ==
  /\ up /\ cmds # <<>> /\ Head(cmds).look /\ cmds' = Tail(cmds)
  /\ look' = (mode = "shut")
  /\ UNCHANGED <<want, shown, n, acks, up, mode, private, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, seen>>
Looks ==
  /\ up /\ look /\ seen' = seen \cup {IF private THEN "secret" ELSE "open"}
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, look>>

(* An answer counts only when it is to the newest command. *)
Confirm ==
  /\ acks # <<>> /\ acks' = Tail(acks)
  /\ shown' = IF Head(acks) = n THEN want ELSE shown
  /\ UNCHANGED <<want, n, cmds, up, mode, private, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>

Kind == IF private THEN "secret" ELSE "open"

(* A moment of picture and sound passes through.                             *)
Moment(speech) ==
  /\ up /\ Records(mode) /\ IsOpen
  /\ LET k == IF mode = "live" THEN Kind ELSE "slate" IN
       /\ sent' = IF net /\ ~practice THEN sent \cup {k} ELSE sent
       /\ files' = [files EXCEPT ![Last].has = @ \cup {k}]
       /\ heard' = IF mode = "live" THEN heard \cup {k} ELSE heard
  /\ IF speech /\ mode = "live" /\ spoken < MaxSpoken
       THEN spoken' = spoken + 1 ELSE spoken' = spoken
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, answered, lines, asks, fails, practice, look, seen>>

(* ---- the speech engine ---- *)
(* Each piece is answered once, with words or with nothing.  What an engine  *)
(* that died had not answered is given to the next from the recording.       *)
Answer(words) ==
  /\ answered < spoken /\ answered' = answered + 1
  /\ lines' = IF words THEN lines + 1 ELSE lines
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent, heard, files, spoken, asks, fails, practice, look, seen>>

(* ---- files to the server ---- *)
Upload(i) ==
  /\ ~practice /\ net /\ files[i].is \in {"closed", "cut"} /\ ~files[i].there
  /\ files' = [files EXCEPT ![i].there = TRUE]
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent, heard, spoken, answered, lines, asks, fails, practice, look, seen>>
Clear(i) ==
  /\ files[i].there /\ ~files[i].gone
  /\ files' = [files EXCEPT ![i].gone = TRUE]
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent, heard, spoken, answered, lines, asks, fails, practice, look, seen>>

(* A practice that is over is thrown away. *)
Throw ==
  /\ practice /\ shown = "Ended" /\ files # <<>> /\ files' = <<>>
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent, heard, spoken, answered, lines, asks, fails, practice, look, seen>>

(* ---- what goes wrong ---- *)
Falls == /\ fails < MaxFails /\ fails' = fails + 1
         /\ up' = FALSE /\ mode' = "off" /\ cmds' = <<>> /\ acks' = <<>>
         /\ files' = IF IsOpen THEN Shut("cut") ELSE files
         /\ shown' = "changing" /\ look' = FALSE /\ UNCHANGED <<practice, seen>>
(* The media helper dies, or the station does and takes it along: what was   *)
(* asked for is on disk and is asked for again.                              *)
Crash ==
  /\ up /\ Falls
  /\ UNCHANGED <<want, n, private, yes, offer, net, sent, heard, spoken, answered, lines, asks>>
(* The computer goes down.  Nobody knows for how long, so a room that was on *)
(* air comes back in recess and waits for the clerk.                         *)
PowerCut ==
  /\ up /\ Falls
  /\ want' = IF want = "Active" THEN "Recess" ELSE want
  /\ yes' = FALSE /\ offer' = FALSE
  /\ UNCHANGED <<n, private, net, sent, heard, spoken, answered, lines, asks>>
Restart ==
  /\ ~up /\ up' = TRUE /\ mode' = "shut"
  /\ Tell(want)
  /\ UNCHANGED <<acks, private, yes, offer, net, sent, heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>
NetFalls == /\ net /\ fails < MaxFails /\ fails' = fails + 1 /\ net' = FALSE
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, sent, heard, files, spoken, answered, lines, asks, practice, look, seen>>
NetBack == /\ ~net /\ net' = TRUE
  /\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, sent, heard, files, spoken, answered, lines, asks, fails, practice, look, seen>>

Ask == \E s \in States : ClerkAsks(s) \/ OtherAsks(s)
AnyAnswer == \E w \in BOOLEAN : Answer(w)
AnyUpload == \E i \in 1..Last : Upload(i)
Next == \/ Ask \/ AskLook \/ MediaLooks \/ Looks \/ Throw \/ RoomCloses \/ MediaDoes \/ Confirm
        \/ (\E b \in BOOLEAN : Moment(b)) \/ AnyAnswer \/ AnyUpload
        \/ (\E i \in 1..Last : Clear(i))
        \/ Crash \/ PowerCut \/ Restart \/ NetFalls \/ NetBack
Spec == Init /\ [][Next]_vars
        /\ WF_vars(MediaDoes) /\ WF_vars(MediaLooks) /\ WF_vars(Confirm) /\ WF_vars(AnyAnswer)
        /\ WF_vars(AnyUpload) /\ WF_vars(Restart) /\ WF_vars(NetBack)

(* ---- the promises ---- *)
TypeOK == /\ want \in States /\ shown \in States \cup {"changing"}
          /\ mode \in {"off", "live", "slate", "shut"} /\ n \in Nat
ClosedStaysInTheRoom ==
  /\ "secret" \notin sent /\ "secret" \notin heard
  /\ \A i \in 1..Last : "secret" \notin files[i].has
LookIsBeforeTheMeeting == "secret" \notin seen /\ (look => mode = "shut")
PracticeStaysHere == practice => sent = {} /\ \A i \in 1..Last : ~files[i].there
OnAirOnlyByTheClerk == want = "Active" => yes
ShownIsTrue == shown # "changing" => mode = ModeOf(shown) /\ shown = want /\ (\A i \in 1..Len(cmds) : cmds[i].look)
OneFileAtATime ==
  /\ \A i \in 1..Last : files[i].is = "open" => i = Last
  /\ IsOpen <=> Records(mode)
NothingLostUnsent == \A i \in 1..Last : files[i].gone => files[i].there
NoHalfFileSent == \A i \in 1..Last : files[i].there => files[i].is # "open"
NoWordsFromNothing == lines <= answered /\ answered <= spoken
\* Every step into being on air follows the clerk's word, or carries on under it.
OnAirStep == [][mode' = "live" /\ mode # "live" => Head(cmds).mode = "live"]_vars
DroppedIsEmpty == [][want = "Idle" /\ want' = "Ended" => files = <<>> /\ sent = {} /\ heard = {}]_vars
Settles == <>[](shown = want)
AllSent == practice \/ <>[](\A i \in 1..Last : files[i].is # "open" => files[i].there)
AllAnswered == <>[](answered = spoken)

\* The files a model needs: one per time on air, and one per fall.
Bound == Last <= MaxFiles
=============================================================================
