-- Channels, plans, ideas and posts: docs/design/14-marketing-hub.md.

-- A page or profile at a network. Until the network lets us post, a person does it by hand.
CREATE TABLE channels (
  channel_id TEXT PRIMARY KEY,
  network TEXT NOT NULL CHECK (network IN ('instagram','facebook','google_business','tiktok','youtube','threads','pinterest','linkedin')),
  name TEXT NOT NULL,
  link TEXT,                                -- its public page
  studio_id TEXT REFERENCES studios,        -- NULL: the whole company. Its clock is the studio's, or the company's
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

-- The weekly times of a channel. "Next free time" takes the first one that no other post has.
CREATE TABLE posting_times (
  channel_id TEXT NOT NULL REFERENCES channels,
  weekday INTEGER NOT NULL CHECK (weekday BETWEEN 0 AND 6), -- 0 is Monday
  local_time TEXT NOT NULL,                 -- 09:30
  PRIMARY KEY (channel_id, weekday, local_time)
) STRICT, WITHOUT ROWID;

-- "January launch": posts, emails, pages and offers with one goal, one budget of dates and one result.
CREATE TABLE marketing_plans (
  plan_id TEXT PRIMARY KEY,
  name TEXT NOT NULL,
  tag TEXT NOT NULL UNIQUE,                 -- the campaign name in every link; never changes
  goal_json TEXT,                           -- PlanGoal: a measure and a target
  from_on TEXT NOT NULL,
  until_on TEXT NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

-- A thought worth keeping. It becomes a post for each channel it goes to.
CREATE TABLE ideas (
  idea_id TEXT PRIMARY KEY,
  title TEXT NOT NULL,
  note TEXT NOT NULL,
  plan_id TEXT REFERENCES marketing_plans,
  author_id TEXT NOT NULL REFERENCES people,
  created_at INTEGER NOT NULL,
  archived_at INTEGER,
  version INTEGER NOT NULL
) STRICT;

CREATE TABLE social_posts (
  social_post_id TEXT PRIMARY KEY,
  channel_id TEXT NOT NULL REFERENCES channels,
  idea_id TEXT REFERENCES ideas,
  plan_id TEXT REFERENCES marketing_plans,
  kind TEXT NOT NULL CHECK (kind IN ('text','image','carousel','reel','story','video')),
  body_json TEXT NOT NULL,                  -- PostBody: title, text, first comment
  state TEXT NOT NULL CHECK (state IN ('draft','waiting_approval','scheduled','reminded','publishing','published','failed','uncertain','cancelled')),
  publish_at INTEGER,                       -- before approval, the time that is asked for
  author_id TEXT NOT NULL REFERENCES people,
  approved_by TEXT REFERENCES people,       -- cleared when the words change, so it asks again
  approver_note TEXT,                       -- why it was sent back
  published_at INTEGER,
  link TEXT,                                -- where it stands
  created_at INTEGER NOT NULL,
  version INTEGER NOT NULL,
  CHECK (state NOT IN ('scheduled','reminded') OR (publish_at IS NOT NULL AND approved_by IS NOT NULL))
) STRICT;
CREATE INDEX social_posts_time ON social_posts (publish_at);
CREATE INDEX social_posts_channel ON social_posts (channel_id, publish_at);
CREATE INDEX social_posts_idea ON social_posts (idea_id);
