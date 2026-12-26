-- What clients asked for when they could not take a time by themselves.
CREATE TABLE appointment_requests (
  request_id TEXT PRIMARY KEY,
  appointment_option_id TEXT NOT NULL REFERENCES appointment_options,
  person_id TEXT NOT NULL REFERENCES people,
  studio_id TEXT NOT NULL REFERENCES studios,
  instructor_id TEXT REFERENCES people,     -- NULL: anyone; the answer names one
  client_place_id TEXT REFERENCES client_places,
  offered_room_id TEXT REFERENCES rooms,
  times_json TEXT NOT NULL,                 -- list of wished times; it can be empty when the message says it
  message TEXT NOT NULL,
  state TEXT NOT NULL CHECK (state IN ('new','offered','agreed','declined','withdrawn')),
  offered_at INTEGER,                       -- the time the studio offers; held in allocations until it expires
  note TEXT NOT NULL,                       -- what the studio wrote with its answer
  session_id TEXT REFERENCES sessions,
  created_at INTEGER NOT NULL,
  expires_at INTEGER NOT NULL               -- of the request, then of the offer; that it is over is worked out, not stored
) STRICT;
CREATE INDEX appointment_requests_open ON appointment_requests (studio_id, created_at) WHERE state IN ('new','offered');
CREATE INDEX appointment_requests_person ON appointment_requests (person_id, created_at);
