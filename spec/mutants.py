#!/usr/bin/env python3
"""Break the specifications on purpose and see that each break is caught.

    spec/mutants.py /path/to/tla2tools.jar

A promise no break can violate is checking nothing.  Each entry names the
break, the text it replaces (exactly once) and the promises that may catch it.
"""
import os, re, subprocess, sys, tempfile
from concurrent.futures import ThreadPoolExecutor
HERE = os.path.dirname(os.path.abspath(__file__))
M = [
 # module, config, what is broken, old, new, caught by
 ("Meeting","Meeting","the window says closed before the media helper has answered",
  'want\' = s /\\ shown\' = "changing"', "want' = s /\\ shown' = s", "ShownIsTrue ClosedStaysInTheRoom"),
 ("Meeting","Meeting","an answer to an older command counts",
  "IF Head(acks) = n THEN want", "IF TRUE THEN want", "ShownIsTrue ClosedStaysInTheRoom"),
 ("Meeting","Meeting","the media helper takes a closed session for being on air",
  '[] s = "Recess" -> "slate" [] OTHER', '[] s = "Recess" -> "slate" [] s = "Closed" -> "live" [] OTHER', "ClosedStaysInTheRoom"),
 ("Meeting","Meeting","an outside system can end a recess onto the air",
  's \\in {"Recess", "Ended"} /\\ May(want, s)\n            /\\ Asked(s)', 'TRUE\n            /\\ Asked("Active")', "OnAirOnlyByTheClerk"),
 ("Meeting","Meeting","a computer that lost power goes back on air by itself",
  'want\' = IF want = "Active" THEN "Recess" ELSE want', "want' = want", "OnAirOnlyByTheClerk"),
 ("Meeting","Meeting","the recording goes on into the closed session",
  'IF ~Records(c.mode) /\\ IsOpen THEN Shut("closed") ELSE files', "files", "OneFileAtATime"),
 ("Meeting","Meeting","a crash leaves the file open",
  'files\' = IF IsOpen THEN Shut("cut") ELSE files', "files' = files", "OneFileAtATime"),
 ("Meeting","Meeting","a file is cleared before the server has it",
  "/\\ files[i].there /\\ ~files[i].gone", '/\\ files[i].is # "open" /\\ ~files[i].gone', "NothingLostUnsent"),
 ("Meeting","Meeting","a file is sent while it is being written",
  'net /\\ files[i].is \\in {"closed", "cut"} /\\', "net /\\", "NoHalfFileSent"),
 ("Meeting","Meeting","the engine writes words nobody said",
  "/\\ answered < spoken /\\ answered' = answered + 1", "/\\ answered < 2 /\\ answered' = answered + 1", "NoWordsFromNothing"),
 ("Meeting","MeetingLive","what is asked while the media helper is away is forgotten by the window",
  "ELSE want' = s /\\ UNCHANGED <<shown, n, cmds>>", "ELSE want' = s /\\ shown' = \"Idle\" /\\ UNCHANGED <<n, cmds>>", "ShownIsTrue Settles"),
 ("Meeting","MeetingLive","nobody asks again after a crash",
  '/\\ ~up /\\ up\' = TRUE /\\ mode\' = "shut"\n  /\\ Tell(want)', '/\\ ~up /\\ up\' = TRUE /\\ mode\' = "shut"\n  /\\ UNCHANGED <<want, shown, n, cmds>>', "Settles"),
 ("Meeting","MeetingLive","a file that was cut is never sent",
  'net /\\ files[i].is \\in {"closed", "cut"} /\\', 'net /\\ files[i].is = "closed" /\\', "AllSent"),
 ("Meeting","MeetingLive","speech an engine died with is forgotten",
  "/\\ WF_vars(AnyAnswer)", "", "AllAnswered"),
 ("Meeting","Meeting","the look before the meeting goes on into a closed session",
  "/\\ look' = FALSE\n  /\\ LET", "/\\ look' = look\n  /\\ LET", "LookIsBeforeTheMeeting"),
 ("Meeting","Meeting","the station asks for the look whenever the room is shut",
  '/\\ up /\\ shown = "Idle" /\\ ~look', '/\\ up /\\ shown \\in {"Idle", "Closed"} /\\ ~look', "LookIsBeforeTheMeeting"),
 ("Meeting","Meeting","the look before the meeting is sent out",
  """THEN "secret" ELSE "open"}
  /\\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net, sent,""", """THEN "secret" ELSE "open"} /\\ sent' = IF practice THEN sent ELSE sent \\cup {"open"}
  /\\ UNCHANGED <<want, shown, n, cmds, acks, up, mode, private, yes, offer, net,""", "DroppedIsEmpty"),
 ("Meeting","Meeting","a practice is streamed as a meeting is",
  "IF net /\\ ~practice THEN sent", "IF net THEN sent", "PracticeStaysHere"),
 ("Meeting","Meeting","the recordings of a practice are uploaded",
  "/\\ ~practice /\\ net", "/\\ net", "PracticeStaysHere"),
 ("Agenda","Agenda","nobody looks at which item was seen",
  "/\\ pressed[w] = item\n", "/\\ item < Items\n", "OneStepEach"),
 ("Agenda","Agenda","an outside system moves it in a closed session",
  '(state = "closed" => w = "clerk")', "TRUE", "ClosedIsStill"),
 ("Agenda","Agenda","the chamber writes over what the municipality has changed",
  "IF own THEN theirs ELSE Head(line).agenda", "Head(line).agenda", "ClerkHasTheLast"),
 ("Agenda","Agenda","the server keeps the agenda it had when the video was made",
  "IF own THEN theirs ELSE", 'IF own \\/ Head(line).state = "ended" THEN theirs ELSE', "Agree"),
 ("Archive","Archive","the master is made before all the files are in",
  "here = Files /\\ master = {}", "here # {} /\\ master = {}", "WholeMaster"),
 ("Archive","Archive","a new draft goes out on an old yes",
  "(asksYes => approved = draft)", "(asksYes => approved > 0)", "ApprovedIsWhatIsOut PublishStep"),
 ("Archive","Archive","nobody is asked",
  "/\\ (asksYes => approved = draft)", "", "ApprovedIsWhatIsOut PublishStep"),
 ("Archive","Archive","a withdrawn meeting is served when the master is late",
  "served' = ~withdrawn", "served' = TRUE", "WithdrawnIsGone"),
 ("Archive","Archive","a message is given up when the server falls",
  "/\\ SF_vars(Deliver)", "", "AllTold"),
]
def one(jar, m):
    module, cfg, what, old, new, by = m
    src = open(f"{HERE}/{module}.tla", encoding="utf-8").read()
    if src.count(old) != 1: return False, f"STALE   {what}: its text is there {src.count(old)} times"
    with tempfile.TemporaryDirectory() as d:
        open(f"{d}/{module}.tla", "w").write(src.replace(old, new))
        # With the liveness ones, the invariants are looked at too.
        extra = "\nINVARIANTS ShownIsTrue\n" if cfg == "MeetingLive" else ""
        open(f"{d}/{cfg}.cfg", "w").write(open(f"{HERE}/{cfg}.cfg").read() + extra)
        r = subprocess.run(["java", "-Xmx2g", "-cp", jar, "tlc2.TLC", "-noGenerateSpecTE", "-workers", "3", "-config", f"{cfg}.cfg", module], cwd=d, capture_output=True, text=True)
    hit = re.search(r"(?:Invariant|(?:Temporal|Action) property) (\w+) (?:is|was) violated", r.stdout)
    name = hit.group(1) if hit else None
    if name in by.split(): return True, f"caught  {what}  ({name})"
    return False, f"MISSED  {what}  (got {name}, exit {r.returncode}) " + " ".join(l for l in r.stdout.splitlines() if "rror" in l)[:300]
def main(jar):
    with ThreadPoolExecutor(4) as ex: done = list(ex.map(lambda m: one(jar, m), M))
    for _, line in done: print(line)
    sys.exit(not all(ok for ok, _ in done))
if __name__ == "__main__": main(os.path.abspath(sys.argv[1]))
