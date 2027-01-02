import { afterAll, beforeAll, expect, it } from 'vitest';
import { serve } from './server.ts';

const server = serve('crates/api/wrangler.jsonc');
const actions = serve('tests/worker/wrangler.jsonc');
beforeAll(() => Promise.all([server.listen(), actions.listen()]));
afterAll(() => Promise.all([server.close(), actions.close()]));

const change = (body: string, headers: Record<string, string> = {}) =>
  server.fetch('/api/v1/company/change', { method: 'POST', body, headers });
const company = {
  name: 'Harbour Yoga',
  default_language: 'en',
  brand: { color: null },
  version: 1,
};
const reference: unknown = expect.stringMatching(/^ref_[0-9a-z]{26}$/);
const problem = (code: string, status: number) => ({ code, status, reference });

it('is healthy once the database has the shape this release expects', async () => {
  const response = await server.fetch('/api/health');
  expect([response.status, await response.text()]).toEqual([200, 'ok']);
});

it('says in one shape what is wrong, and never lets it be kept', async () => {
  const key = { 'Idempotency-Key': 'a-key-of-one-press' };
  const wrong = [
    [await server.fetch('/api/instance'), problem('not_set_up', 503)],
    [await server.fetch('/api/nothing'), problem('not_found', 404)],
    [await change('{', key), problem('unreadable_request', 400)],
    [await change(JSON.stringify(company)), problem('needs_idempotency_key', 400)],
    [await change(JSON.stringify(company), key), problem('needs_sign_in', 401)],
    [await change('x'.repeat(300_000), key), problem('too_large', 413)],
  ] as const;
  for (const [response, expected] of wrong) {
    expect(await response.json()).toEqual(expected);
    expect(response.status).toBe(expected.status);
    expect(response.headers.get('Cache-Control')).toBe('no-store');
  }
});

it('lets the form of Stripe in only where someone pays', async () => {
  for (const [path, isAllowed] of [
    ['/', false],
    ['/prices', false],
    ['/payday', false],
    ['/pay/ord_1', true],
    ['/pay/card/stu_1', true],
  ] as const) {
    const response = await server.fetch(path);
    // Two of them would both count, and the stricter one would win.
    const rules = response.headers.get('Content-Security-Policy') ?? '';
    expect(rules.match(/default-src/g), path).toHaveLength(1);
    expect(rules.includes('https://js.stripe.com'), path).toBe(isAllowed);
    expect(response.headers.get('Referrer-Policy'), path).toBeTruthy();
  }
});

it('leads an unknown short link to the start, and takes only an opening', async () => {
  const opened = await server.fetch('/l/7k3mx9a', { redirect: 'manual' });
  expect([opened.status, opened.headers.get('Location')]).toEqual([302, '/']);
  expect(opened.headers.get('Cache-Control')).toBe('no-store');
  const posted = await server.fetch('/l/7k3mx9a', { method: 'POST' });
  expect(posted.status).toBe(405);
});

it('asks a person before it stops their emails, and stops nothing for a link that is not ours', async () => {
  const link = '/u/per_00000000010000000000000000.x';
  const opened = await server.fetch(link, { redirect: 'manual' });
  const page = '/stop/per_00000000010000000000000000.x';
  expect([opened.status, opened.headers.get('Location')]).toEqual([302, page]);
  const pressed = await server.fetch(link, {
    method: 'POST',
    body: 'List-Unsubscribe=One-Click',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
  });
  expect(await pressed.json()).toEqual(problem('not_found', 404));
});

it('hears no news from a service that nobody connected', async () => {
  const news = await server.fetch('/hooks/con_00000000010000000000000000', {
    method: 'POST',
    body: '{}',
  });
  expect(await news.json()).toEqual(problem('not_found', 404));
  expect((await server.fetch('/hooks/x')).status).toBe(404);
  const answer = await server.fetch('/hooks/texts/mer_00000000010000000000000000.x', {
    method: 'POST',
    body: 'From=%2B13055550123&Body=STOP',
    headers: { 'Content-Type': 'application/x-www-form-urlencoded' },
  });
  expect(await answer.json()).toEqual(problem('not_found', 404));
  const old = '/hooks/old/con_00000000010000000000000000';
  const told = await server.fetch(old, { method: 'POST', body: '{}' });
  expect(await told.json()).toEqual(problem('not_found', 404));
  expect((await server.fetch(old, { method: 'HEAD' })).status).toBe(404);
});

it('takes an answer from a website only with its key', async () => {
  const answer = '/hooks/answers/imp_00000000010000000000000000';
  const refused = await server.fetch(answer, { method: 'POST', body: '{}' });
  expect(await refused.json()).toEqual(problem('not_allowed', 403));
  expect((await server.fetch(answer, { method: 'GET' })).status).toBe(404);
});

it('serves the web app, which may load nothing from elsewhere', async () => {
  for (const path of ['/', '/schedule']) {
    const response = await server.fetch(path);
    expect(await response.text()).toContain('<div id="app">');
    expect(response.headers.get('Content-Security-Policy')).toContain("default-src 'none'");
  }
});

it("runs every action's example on the platform's database", async () => {
  const response = await actions.fetch('/ACTIONS/examples/run');
  const lines = (await response.text()).split('\n');
  expect(lines.length).toBeGreaterThan(1);
  // Their examples name what only a real sign-in makes, or come too late.
  expect(lines.filter((line) => !/^\w+ \{/.test(line))).toEqual([
    'set_up failed: AlreadySetUp',
    'finish_email_sign_in failed: CodeOver',
    'sign_in_with_password failed: WrongPassword',
    'finish_passkey_sign_in failed: CodeOver',
    'start_outside_sign_in failed: NotFound',
    'finish_outside_sign_in failed: CodeOver',
    'start_confirm failed: NotFound',
    'finish_second_step failed: CodeOver',
    'confirm_authenticator failed: WrongCode',
    'finish_passkey failed: CodeOver',
    'remove_passkey failed: NotFound',
    'renew_recovery_codes failed: NotFound',
    'remove_authenticator failed: NotFound',
    'end_session failed: NotFound',
    'erase_me failed: NotSettled',
    'finish_my_email failed: CodeOver',
    'make_my_main_email failed: NotFound',
    'remove_my_email failed: NotFound',
    'remove_my_service failed: NotFound',
    'sign_out failed: NotFound',
    'connect_card_account failed: ServiceUnavailable',
    'disconnect_card_account failed: NotFound',
    'place_card_reader failed: ServiceUnavailable',
    'remove_card_reader failed: NotFound',
    'start_connection failed: AppNotRegistered',
    'finish_connection failed: CodeOver',
    'connect_with_key failed: ServiceUnavailable',
    'disconnect_app failed: NotFound',
    'unlock_desk failed: NotFound',
    'register_desk_computer failed: NotFound',
    'change_desk_computer failed: NotFound',
    'open_desk_computer failed: NotFound',
    'end_desk_computer failed: NotFound',
    'start_site_sign_in failed: OriginNotListed',
    'finish_site_sign_in failed: OriginNotListed',
    'renew_site_session failed: OriginNotListed',
    'end_site_session failed: OriginNotListed',
    'get_site_sign_in_asked failed: OriginNotListed',
    'get_openid_asked failed: OriginNotListed',
    'allow_openid failed: OriginNotListed',
    'allow_site_sign_in failed: OriginNotListed',
    'end_my_site_session failed: NotFound',
    'change_site failed: NotFound',
    'remove_site failed: NotFound',
    'create_site_key failed: NotFound',
    'end_site_key failed: NotFound',
    'set_site_build failed: NotFound',
    'replace_webhook_secret failed: NotFound',
    'resume_webhook failed: NotFound',
    'remove_webhook failed: NotFound',
    'change_role failed: NotFound',
    'archive_role failed: NotFound',
    // The address goes only with a first role, and the one in the examples has a role already.
    'give_role failed: WrongFields',
    'take_role failed: LastOwner',
    'rename_client_level failed: NotFound',
    'order_client_levels failed: ChangedMeanwhile',
    'archive_client_level failed: NotFound',
    'give_client_level failed: NotFound',
    'end_client_level failed: NotFound',
    'change_studio failed: NotFound',
    'open_studio failed: NotFound',
    'close_studio failed: NotFound',
    'create_location failed: NotFound',
    'change_location failed: NotFound',
    'archive_location failed: NotFound',
    'create_room failed: NotFound',
    'change_room failed: NotFound',
    'archive_room failed: NotFound',
    'change_service failed: NotFound',
    'archive_service failed: NotFound',
    'change_form failed: NotFound',
    'publish_form failed: NotFound',
    'set_form_services failed: NotFound',
    'archive_form failed: NotFound',
    'list_at_desk failed: NotFound',
    'change_product failed: NotFound',
    'archive_product failed: NotFound',
    'set_price failed: NotFound',
    'end_price failed: NotFound',
    'change_discount failed: NotFound',
    'end_tax_rate failed: NotFound',
    'add_expense failed: NotLive',
    'remove_expense failed: NotFound',
    'get_cash_drawer failed: NotFound',
    'count_cash failed: NotFound',
    'watch_video failed: ServiceUnavailable',
    'start_video failed: ServiceUnavailable',
    'check_videos failed: ServiceUnavailable',
    'change_video failed: NotFound',
    'bring_in_videos failed: ServiceUnavailable',
    'remove_video failed: NotFound',
    'sign_up_for_webinar failed: NotFound',
    'say_host_is_here failed: NotFound',
    'leave_webinar failed: NotFound',
    'claim_live_gift failed: NotFound',
    'invite_to_meeting failed: NotFound',
    'report_live_trouble failed: NotFound',
    'get_live_guests failed: NotFound',
    'plan_live failed: NotFound',
    'change_live failed: NotFound',
    'stop_live failed: NotFound',
    'change_person failed: ChangedMeanwhile',
    'archive_person failed: InUse',
    'remove_contact failed: NotFound',
    'let_client_in failed: NotFound',
    'make_main_contact failed: NotFound',
    'set_guardian failed: NotFound',
    'remove_guardian failed: NotFound',
    'change_tag failed: NotFound',
    'archive_tag failed: NotFound',
    'tag_person failed: NotFound',
    'list_notes failed: NotFound',
    'compare_records failed: NotFound',
    'join_records failed: NotFound',
    'keep_apart failed: NotFound',
    'erase_person failed: NotSettled',
    'write_note failed: NotFound',
    'change_note failed: NotFound',
    'remove_note failed: NotFound',
    'sign_out_person failed: NotFound',
    'block_sign_in failed: NotFound',
    'allow_sign_in failed: NotFound',
    'reset_second_factor failed: NotFound',
    'change_channel failed: NotFound',
    'set_posting_times failed: NotFound',
    'archive_channel failed: NotFound',
    'change_marketing_plan failed: NotFound',
    'archive_marketing_plan failed: NotFound',
    'change_idea failed: NotFound',
    'archive_idea failed: NotFound',
    'create_posts failed: NotFound',
    'change_post failed: NotFound',
    'ask_post_approval failed: NotFound',
    'approve_post failed: NotFound',
    'send_post_back failed: NotFound',
    'move_post failed: NotFound',
    'cancel_post failed: NotFound',
    'mark_posted failed: NotFound',
    'connect_texts failed: ServiceUnavailable',
    'check_texts failed: NotFound',
    'set_text_limit failed: NotFound',
    'disconnect_texts failed: NotFound',
    'set_my_texts failed: NotFound',
    'stop_marketing failed: NotFound',
    'pause_we_miss_you failed: NotFound',
    'look_at_letter failed: NotFound',
    'answer_letter failed: NotFound',
    'take_letter_offer failed: NotFound',
    'set_letter_language failed: NotFound',
    'count_auto_email failed: NotFound',
    'count_audience failed: NotFound',
    'create_campaign failed: NotFound',
    'change_campaign failed: NotFound',
    'schedule_campaign failed: NotFound',
    'cancel_campaign failed: NotFound',
    'test_campaign failed: NotFound',
    'change_auto_email failed: NotFound',
    'turn_auto_email failed: NotFound',
    'test_auto_email failed: NotFound',
    'change_media failed: NotFound',
    'remove_media failed: NotFound',
    'plan_result failed: NotFound',
    'set_plan_of_code failed: NotFound',
    'change_short_link failed: NotFound',
    'list_feed_posts failed: NotFound',
    'create_feed failed: NotFound',
    'change_feed failed: NotFound',
    'hide_feed_post failed: NotFound',
    'remove_feed failed: NotFound',
    'show_feed failed: NotFound',
    'change_experiment failed: NotFound',
    'start_experiment failed: NotFound',
    'pause_experiment failed: NotFound',
    'decide_experiment failed: NotFound',
    'cancel_experiment failed: NotFound',
    'get_flag_rules failed: NotAllowed',
    'approve_flag_plan failed: NotFound',
    'cancel_flag_plan failed: NotFound',
    'get_flag_test_results failed: NotFound',
    'change_flag_test failed: NotFound',
    'start_flag_test failed: NotFound',
    'stop_flag_test failed: NotFound',
    'list_flag_test_visitors failed: NotFound',
    'remove_flag_trigger failed: NotFound',
    'get_board failed: NotFound',
    'get_week_plan failed: NotFound',
    'get_task failed: NotFound',
    'list_closed_tasks failed: NotFound',
    'create_task failed: NotFound',
    'change_task failed: NotFound',
    'move_task failed: NotFound',
    'postpone_task failed: NotFound',
    'comment_on_task failed: NotFound',
    'create_project failed: NotFound',
    'change_project failed: NotFound',
    'get_time_card failed: NotFound',
    'list_time_cards failed: NotFound',
    'get_pay_hours failed: NotFound',
    'save_time_line failed: NotFound',
    'remove_time_line failed: NotFound',
    'send_week failed: NotFound',
    'approve_week failed: WrongMoment',
    'give_back_week failed: WrongMoment',
    'set_hour_limits failed: NotFound',
    'set_pay_period failed: NotFound',
    'list_pay failed: NotFound',
    'get_pay_statement failed: NotFound',
    'list_pay_terms failed: NotFound',
    'agree_pay failed: NotFound',
    'end_pay_terms failed: NotFound',
    'add_pay_extra failed: NotFound',
    'remove_pay_extra failed: NotFound',
    'hold_pay failed: NotFound',
    'release_pay failed: NotFound',
    'mark_pay_paid failed: NotFound',
    'get_schedule failed: NotFound',
    'get_office_schedule failed: NotFound',
    'create_session failed: NotFound',
    'change_session failed: NotFound',
    'open_session failed: NotFound',
    'cancel_session failed: NotFound',
    'ask_for_substitute failed: NotFound',
    'answer_substitute failed: NotFound',
    'decide_substitute failed: NotFound',
    'stop_substitute failed: NotFound',
    'get_substitute_rules failed: NotFound',
    'set_substitute_rules failed: NotFound',
    'get_desk_rules failed: NotFound',
    'set_desk_rules failed: NotFound',
    'set_service_teachers failed: NotFound',
    'list_courses failed: NotFound',
    'list_course_runs failed: NotFound',
    'list_course_people failed: NotFound',
    'create_course_run failed: NotFound',
    'change_course_run failed: NotFound',
    'add_course_session failed: NotFound',
    'open_course_run failed: NotFound',
    'cancel_course_run failed: NotFound',
    'leave_course failed: NotFound',
    'list_series failed: NotFound',
    'get_series_reach failed: NotFound',
    'create_series failed: NotFound',
    'change_series failed: NotFound',
    'end_series failed: NotFound',
    'get_booking_options failed: NotFound',
    'get_fee_terms failed: NotFound',
    'get_late_cost failed: NotFound',
    'book_session failed: NotFound',
    'cancel_booking failed: NotFound',
    'list_classes_to_change_to failed: NotFound',
    'change_class failed: NotFound',
    'get_my_arrival failed: NotFound',
    'check_myself_in failed: NotFound',
    'get_roster failed: NotFound',
    'find_at_desk failed: NotFound',
    'book_for_client failed: NotFound',
    'cancel_for_client failed: NotFound',
    'change_class_for_client failed: NotFound',
    'check_in failed: NotFound',
    'undo_check_in failed: NotFound',
    'mark_no_show failed: NotFound',
    'forgive_booking failed: NotFound',
    'use_pass failed: NotFound',
    'give_pass failed: NotFound',
    'change_pass_visits failed: NotFound',
    'set_pass_end failed: NotFound',
    'freeze_pass failed: NotFound',
    'unfreeze_pass failed: NotFound',
    'end_pass failed: NotFound',
    'get_sales_days failed: NotFound',
    'get_order failed: NotFound',
    'start_sale failed: NotFound',
    'pay_sale failed: NotFound',
    'start_checkout failed: NotFound',
    'get_card_form failed: NotFound',
    'show_payment_box failed: NeedsSignIn',
    'start_saved_card failed: NeedsSignIn',
    'open_saved_cards failed: NeedsSignIn',
    'pay_in_box failed: NeedsSignIn',
    'go_on_in_box failed: NeedsSignIn',
    'check_checkout failed: NotFound',
    'leave_checkout failed: NotFound',
    'get_save_card_form failed: NotFound',
    'check_my_cards failed: NotFound',
    'use_my_card failed: NotFound',
    'remove_my_card failed: NotFound',
    'pay_my_bill failed: NotFound',
    'drop_sale failed: NotFound',
    'list_desk_readers failed: NotFound',
    'pay_at_reader failed: NotFound',
    'check_reader failed: NotFound',
    'stop_reader failed: NotFound',
    'refund_order failed: NotFound',
    'settle_dispute failed: NotFound',
    'change_credit failed: NotFound',
    'get_gift_card_code failed: NotFound',
    'use_gift_card failed: UnknownGiftCard',
    'use_gift_card_for_client failed: UnknownGiftCard',
    'note_money_returned failed: NotFound',
    'freeze_membership failed: NotFound',
    'freeze_my_membership failed: NotFound',
    'unfreeze_membership failed: NotFound',
    'unfreeze_my_membership failed: NotFound',
    'end_membership failed: NotFound',
    'end_my_membership failed: NotFound',
    'keep_membership failed: NotFound',
    'keep_my_membership failed: NotFound',
    'resume_billing failed: NotFound',
    'waive_period failed: NotFound',
    'let_bill_go failed: NotFound',
    'get_booking_rules failed: NotFound',
    'set_booking_rules failed: NotFound',
    'list_free_times failed: NotFound',
    'book_appointment failed: NotFound',
    'move_appointment failed: NotFound',
    'book_appointment_for_client failed: NotFound',
    'move_appointment_for_client failed: NotFound',
    'create_appointment_option failed: WrongFields',
    'change_appointment_option failed: NotFound',
    'archive_appointment_option failed: NotFound',
    'set_bookable_hours failed: NotFound',
    'set_time_rules failed: ChangedMeanwhile',
    'request_appointment failed: NotFound',
    'accept_offer failed: NotFound',
    'withdraw_request failed: NotFound',
    'answer_request failed: NotFound',
    'list_standing_times failed: NotFound',
    'start_standing_time failed: NotFound',
    'end_standing_time failed: NotFound',
    'remove_my_place failed: NotFound',
    'list_client_places failed: NotFound',
    'add_client_place failed: NotFound',
    'remove_client_place failed: NotFound',
    'set_travel_time failed: NotFound',
    'get_visit_address failed: NotFound',
    'get_my_form failed: NotFound',
    'sign_form failed: NotFound',
    'list_client_forms failed: NotFound',
    'get_client_form failed: NotFound',
    'note_paper_form failed: NotFound',
    'remove_form_scan failed: NotFound',
    'get_change_set failed: NotFound',
    'apply_changes failed: NotFound',
    'refuse_changes failed: NotFound',
    'get_access_asked failed: UnknownProgram',
    'allow_agent failed: UnknownProgram',
    'end_grant failed: NotFound',
    'remove_program failed: NotFound',
    'compare_backup failed: NotFound',
    'try_backup failed: NotFound',
    'forget_deployment failed: NotFound',
    'read_test_variables failed: NotAllowed',
    'read_export failed: NotFound',
    'read_all_tables failed: NotFound',
    'list_import_rows failed: NotFound',
    'get_practice failed: NotFound',
    'explain_difference failed: NotFound',
    'start_import failed: NotFound',
    'connect_old_system failed: ServiceUnavailable',
    'disconnect_old_system failed: NotFound',
    'hear_old_system failed: NotFound',
    'make_answer_key failed: NotFound',
    'end_answer_key failed: NotFound',
    'start_import_file failed: NotFound',
    'set_import_file failed: NotFound',
    'decide_import_names failed: NotFound',
    'run_import failed: NotFound',
    'cut_over failed: NotFound',
    'make_move_ticket failed: NeedsStrongSignIn',
    'get_move failed: NotFound',
    'end_move failed: NotFound',
  ]);
});
