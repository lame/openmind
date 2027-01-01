-- A made-up studio of any size, for `holding.rs`. `size` says how many sessions and clients it has, and
-- what time it is. Its sessions are of the last three years and the next month, with seven bookings
-- each, and everyone pays with packs.
-- Its ids end in `a`, so that none is made a second time by what runs here.
INSERT INTO company VALUES (1,'com_0000000001000000000000000a','Harbour','en','{}','{}',1,0);
INSERT INTO merchants VALUES ('mer_0000000001000000000000000a','Harbour','USD','America/New_York','none','live',1,0);
WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM c WHERE n < 3)
INSERT INTO studios SELECT printf('stu_%010d000000000000000a',n),'both','mer_0000000001000000000000000a','s'||n,'S'||n,'America/New_York','en','{}','open',0,1 FROM c;
INSERT INTO services (service_id,kind,slug,copy_json,minutes,default_capacity,delivery,version) VALUES
 ('svc_0000000001000000000000000a','class','a','{"en":{"name":"Flow","summary":"","description":""}}',60,12,'in_person',1);
WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM c WHERE n < (SELECT people FROM size)+100)
INSERT INTO people (person_id,given_name,family_name,home_studio_id,state,created_at,updated_at)
 SELECT printf('per_%010d000000000000000a',n),'Name'||(n%1700),'Fam'||(n*7%1900),printf('stu_%010d000000000000000a',n%3+1),'active',0,0 FROM c;
INSERT INTO contact_points (contact_point_id,person_id,kind,value,sign_in,is_primary)
 SELECT 'cnt'||substr(person_id,4),person_id,'email',lower(given_name)||substr(person_id,5,10)||'@example.com',1,1 FROM people;
INSERT INTO person_words SELECT lower(given_name),person_id FROM people UNION SELECT lower(family_name),person_id FROM people;
INSERT INTO consents SELECT person_id,'email','marketing','granted','sign_up',0 FROM people;
INSERT INTO role_grants VALUES ('rol_0000000001000000000000000a','per_0000000001000000000000000a','owner',NULL,NULL,NULL,0,NULL);
WITH RECURSIVE c(n) AS (SELECT 2 UNION ALL SELECT n+1 FROM c WHERE n < 50)
INSERT INTO role_grants SELECT printf('rol_%010d000000000000000a',n),printf('per_%010d000000000000000a',n),'instructor',NULL,printf('stu_%010d000000000000000a',n%3+1),NULL,0,NULL FROM c;
WITH RECURSIVE c(n) AS (SELECT 1 UNION ALL SELECT n+1 FROM c WHERE n < (SELECT sessions FROM size)),
 d AS (SELECT n, (SELECT now FROM size)/86400000*86400000 + CAST((n*1125/(SELECT sessions FROM size)) - 1095 AS INTEGER)*86400000 + (11+n%12)*3600000 AS at FROM c)
INSERT INTO sessions (session_id,service_id,studio_id,starts_at,ends_at,local_on,local_time,capacity,state,place,version)
 SELECT printf('ses_%010d000000000000000a',n),'svc_0000000001000000000000000a',printf('stu_%010d000000000000000a',n%3+1),at,at+3600000,
  date(at/1000,'unixepoch'),printf('%02d:00',6+n%12),12,iif(at+3600000<(SELECT now FROM size),'finished','open'),'studio',1 FROM d;
INSERT INTO session_staff SELECT session_id,printf('per_%010d000000000000000a',2+CAST(substr(session_id,5,10) AS INTEGER)%49),'lead',NULL FROM sessions;
INSERT INTO allocations SELECT 'all'||substr(session_id,4),'person',printf('per_%010d000000000000000a',2+CAST(substr(session_id,5,10) AS INTEGER)%49),starts_at,ends_at,'session',session_id,NULL FROM sessions;
WITH RECURSIVE k(k) AS (SELECT 0 UNION ALL SELECT k+1 FROM k WHERE k < 6),
 s AS (SELECT session_id, CAST(substr(session_id,5,10) AS INTEGER) AS n, starts_at, state FROM sessions)
INSERT INTO bookings (booking_id,session_id,person_id,attendance_mode,state,source,created_at,version)
 SELECT printf('bkg_%010d000000000000000a',n*10+k),session_id,
  printf('per_%010d000000000000000a',100+(n*(SELECT people FROM size)*4/5/(SELECT sessions FROM size))+(n*7919+k*37)%((SELECT people FROM size)/5)),'in_person',
  CASE WHEN state='open' THEN 'booked' WHEN (n+k)%15=0 THEN 'no_show' WHEN (n+k)%15=1 THEN 'late_cancelled' ELSE 'attended' END,
  'client',starts_at-86400000,1 FROM s,k ORDER BY n,k;
INSERT INTO products VALUES
 ('prd_0000000001000000000000000a','mer_0000000001000000000000000a','pack','{"en":{"name":"Ten","summary":""}}','{"type":"pack","uses":10,"valid":{"starts":"first_use","lasts":{"type":"days","count":90}}}','none',NULL,NULL,1,1,NULL),
 ('prd_0000000002000000000000000a','mer_0000000001000000000000000a','membership','{"en":{"name":"Month","summary":""}}','{"type":"membership","every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null}','none',NULL,NULL,1,1,NULL);
CREATE TEMP TABLE v AS SELECT b.booking_id,b.person_id,b.state,s.starts_at AS at,s.local_on AS day,s.studio_id,
  (row_number() OVER (PARTITION BY b.person_id ORDER BY s.starts_at)-1)/10 AS pack FROM bookings b JOIN sessions s USING(session_id);
CREATE TEMP TABLE p AS SELECT row_number() OVER (ORDER BY min(at)) AS n,person_id,pack,min(at) AS at,min(day) AS day,min(studio_id) AS studio_id FROM v GROUP BY person_id,pack;
CREATE INDEX temp.p_i ON p(person_id,pack);
INSERT INTO entitlements SELECT printf('pas_%010d000000000000000a',n),person_id,'prd_0000000001000000000000000a','mer_0000000001000000000000000a','order',printf('oln_%010d000000000000000a',n),10,15000,day,date(day,'+90 days'),'active',at FROM p;
INSERT INTO entitlement_uses SELECT 'use'||substr(booking_id,4),printf('pas_%010d000000000000000a',p.n),booking_id,1,'booking',0,1500,NULL,v.at FROM v JOIN p USING(person_id,pack) ORDER BY booking_id;
INSERT INTO orders (order_id,number,merchant_id,studio_id,buyer_id,channel,state,currency,subtotal_cents,discount_cents,tax_cents,tip_cents,total_cents,created_at,paid_at,version)
 SELECT printf('ord_%010d000000000000000a',n),n,'mer_0000000001000000000000000a',studio_id,person_id,'web','paid','USD',15000,0,0,0,15000,at,at,1 FROM p;
INSERT INTO order_lines (order_line_id,order_id,product_id,quantity,unit_cents,discount_cents,tax_cents,total_cents,fulfil_json)
 SELECT printf('oln_%010d000000000000000a',n),printf('ord_%010d000000000000000a',n),'prd_0000000001000000000000000a',1,15000,0,0,15000,'"pass"' FROM p;
INSERT INTO payments (payment_id,order_id,merchant_id,tender,amount_cents,platform_fee_base_cents,state,attempt,idempotency_key,created_at,settled_at)
 SELECT printf('pay_%010d000000000000000a',n),printf('ord_%010d000000000000000a',n),'mer_0000000001000000000000000a','card',15000,15000,'succeeded',1,'k'||n,at,at FROM p;
INSERT INTO memberships (membership_id,person_id,payer_id,product_id,merchant_id,studio_id,state,terms_json,anchor_day,started_on,next_bill_on,end_on,created_at,version)
 SELECT 'mbr'||substr(person_id,4),person_id,person_id,'prd_0000000002000000000000000a','mer_0000000001000000000000000a',home_studio_id,
  iif(rowid%2,'active','ended'),'{"terms":{"every":{"type":"months","count":1},"uses":{"type":"unlimited"},"commitment":null,"freeze":{"type":"never"},"sign_up_fee":0,"rollover":null},"price":9900}',1,
  date((SELECT now FROM size)/1000,'unixepoch','start of month','-12 months'),date((SELECT now FROM size)/1000,'unixepoch','start of month','+1 month'),iif(rowid%2,NULL,date((SELECT now FROM size)/1000,'unixepoch','-40 days')),0,1 FROM people WHERE rowid>100 AND rowid%7=0;
WITH RECURSIVE k(k) AS (SELECT 0 UNION ALL SELECT k+1 FROM k WHERE k < 12)
INSERT INTO billing_periods (membership_id,period_from_on,period_until_on,number,amount_cents,earned_cents,earned_until_on,state)
 SELECT membership_id,date(started_on,'+'||k||' months'),date(started_on,'+'||(k+1)||' months'),k+1,9900,iif(k<12,9900,0),iif(k<12,date(started_on,'+'||(k+1)||' months'),date(started_on,'+'||k||' months')),'paid' FROM memberships,k;
INSERT INTO journal_entries SELECT printf('jrn_%010d000000000000000a',n*2),'mer_0000000001000000000000000a',studio_id,day,'sale','order',printf('ord_%010d000000000000000a',n),1,NULL,at FROM p;
INSERT INTO journal_entries SELECT printf('jrn_%010d000000000000000a',n*2+1),'mer_0000000001000000000000000a',studio_id,day,'payment','payment',printf('pay_%010d000000000000000a',n),1,NULL,at FROM p;
INSERT INTO journal_entries SELECT printf('jrn_%010d000000000000000a',100000000+CAST(substr(booking_id,5,10) AS INTEGER)),'mer_0000000001000000000000000a',studio_id,day,'revenue_earned','pass_use','use'||substr(booking_id,4),1,NULL,at FROM v WHERE state<>'booked';
INSERT INTO journal_lines SELECT entry_id,1,CASE kind WHEN 'sale' THEN 'receivable' WHEN 'payment' THEN 'provider_clearing' ELSE 'deferred_revenue' END,iif(kind='revenue_earned',1500,15000),NULL FROM journal_entries;
INSERT INTO journal_lines SELECT entry_id,2,CASE kind WHEN 'sale' THEN 'deferred_revenue' WHEN 'payment' THEN 'receivable' ELSE 'revenue_classes' END,iif(kind='revenue_earned',-1500,-15000),NULL FROM journal_entries;
INSERT INTO earned_uses SELECT 'use'||substr(booking_id,4),at FROM v WHERE state<>'booked';
INSERT INTO events (kind,studio_id,subject_kind,subject_id,actor_kind,actor_id,event_json,at) SELECT 'BookingMoved',studio_id,'booking',booking_id,'person',person_id,'{"booking":"'||booking_id||'"}',at FROM v ORDER BY at;
INSERT INTO effects SELECT 'eff'||substr(booking_id,4),'TellOfBookings','{"type":"tell_of_bookings","person":"'||person_id||'"}','mer_0000000001000000000000000a','background','t:'||booking_id,'safe','person:'||person_id,'done',1,at,at,NULL,NULL,at FROM v;
-- None is of the last ten minutes, as at a studio at rest.
INSERT INTO command_receipts SELECT person_id,booking_id,'book_session','h','{}',min(at,(SELECT now FROM size)-3600000) FROM v;
INSERT INTO imports (import_id,merchant_id,studio_id,source,future_uses,state,round,started_by,started_at) VALUES ('imp_0000000001000000000000000a','mer_0000000001000000000000000a','stu_0000000001000000000000000a','csv','not_yet','moved',1,'per_0000000001000000000000000a',0);
INSERT INTO past_visits SELECT 'imp_0000000001000000000000000a',booking_id,person_id,'Flow',NULL,date(day,'-'||(rowid%5*150)||' days'),'attended' FROM v WHERE rowid%2;
INSERT INTO auto_emails (studio_id,occasion,is_on,number,link,letters_json,origin,approved_by,version)
 SELECT studio_id,o.column1,1,o.column2,NULL,'{}','https://harbour.example','per_0000000001000000000000000a',1 FROM studios,
  (VALUES ('first_visit',1),('stayed_away',21),('pass_ends_soon',21),('pass_ends_last',7),('review',5)) AS o;
INSERT INTO campaigns (campaign_id,studio_id,name,audience_json,letters_json,state,author_id,created_at,version)
 SELECT printf('cmp_%010d000000000000000a',a.column1),'stu_0000000001000000000000000a','News',a.column2,'{}','draft','per_0000000001000000000000000a',0,1 FROM
  (VALUES (1,'{"of":"studio"}'),(2,'{"of":"company"}'),(3,'{"of":"company","away_for_days":60}'),(4,'{"of":"studio","visited_within_days":365,"min_visits":5}'),
   (5,'{"of":"company","first_visit_within_days":90}'),(6,'{"of":"company","pass_ends_within_days":30}'),(7,'{"of":"company","holds":"nothing"}')) AS a;
INSERT INTO exports SELECT 'xpt_0000000001000000000000000a','per_0000000001000000000000000a',now FROM size;
INSERT INTO passkeys VALUES ('key','per_0000000001000000000000000a','',0,'',0,NULL);
INSERT INTO report_emails VALUES ('per_0000000001000000000000000a','month',NULL,'2026-11-30');
DROP TABLE v; DROP TABLE p; DROP TABLE size;
