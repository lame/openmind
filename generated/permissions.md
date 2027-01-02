# Who may do what

Made from the list of actions by `npm run gen`. What an action asks for is worked out from its example.

| Action | Risk | A person needs | An agent needs | Called from |
| --- | --- | --- | --- | --- |
| `get_instance` | Reads | `Public` | ReadPublic | StudioSites |
| `get_outages` | Reads | `Public` | ReadPublic | StudioSites |
| `note_browser` | Draft | `Public` | only a person | StudioSites |
| `get_browser_use` | Reads | `Can(CompanyEdit, Company)` | ReadStudio | OwnPages |
| `set_older_clients` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `set_up` | Access | `Public` | only a person | OwnPages |
| `get_first_steps` | Reads | `Can(CompanyEdit, Company)` | ReadStudio | OwnPages |
| `leave_out_first_step` | Draft | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `list_started_forms` | Reads | `SignedIn` | only a person | OwnPages |
| `keep_started_form` | Draft | `SignedIn` | only a person | OwnPages |
| `drop_started_form` | Draft | `SignedIn` | only a person | OwnPages |
| `start_email_sign_in` | ReachesPeople | `Public` | only a person | OwnPages |
| `finish_email_sign_in` | Change | `Public` | only a person | OwnPages |
| `sign_in_with_password` | Change | `Public` | only a person | OwnPages |
| `start_passkey_sign_in` | Change | `Public` | only a person | OwnPages |
| `finish_passkey_sign_in` | Change | `Public` | only a person | OwnPages |
| `start_outside_sign_in` | Change | `Public` | only a person | OwnPages |
| `finish_outside_sign_in` | Change | `Public` | only a person | OwnPages |
| `start_confirm` | Change | `SignedIn` | only a person | OwnPages |
| `finish_second_step` | Change | `Public` | only a person | OwnPages |
| `set_password` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `start_authenticator` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `confirm_authenticator` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `list_passkeys` | Reads | `SignedIn` | only a person | OwnPages |
| `start_passkey` | Change | `Fresh(SignedIn)` | only a person | OwnPages |
| `finish_passkey` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `remove_passkey` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `renew_recovery_codes` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `remove_authenticator` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `get_me` | Reads | `SignedIn` | only a person | OwnPages |
| `update_me` | Change | `SignedIn` | only a person | StudioSites |
| `get_my_favorites` | Reads | `SignedIn` | only a person | OwnPages |
| `set_my_favorites` | Draft | `SignedIn` | only a person | OwnPages |
| `list_sessions` | Reads | `SignedIn` | only a person | OwnPages |
| `end_session` | Access | `SignedIn` | only a person | OwnPages |
| `sign_out_elsewhere` | Access | `SignedIn` | only a person | OwnPages |
| `look_at_my_erasure` | Reads | `SignedIn` | only a person | OwnPages |
| `erase_me` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `list_my_emails` | Reads | `SignedIn` | only a person | OwnPages |
| `start_my_email` | ReachesPeople | `Fresh(SignedIn)` | only a person | OwnPages |
| `finish_my_email` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `make_my_main_email` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `remove_my_email` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `remove_my_service` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `sign_out` | Change | `SignedIn` | only a person | OwnPages |
| `get_company` | Reads | `Can(CompanyEdit, Company)` | ReadStudio | OwnPages |
| `change_company` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_sign_in_providers` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `connect_card_account` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `disconnect_card_account` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `get_card_readers` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `place_card_reader` | Change | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `remove_card_reader` | Change | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `start_connection` | Access | `CanSomewhere(TasksEdit)` | only a person | OwnPages |
| `finish_connection` | Access | `AnyOf([Can(ConnectionsEdit, Company), CanSomewhere(TasksEdit)])` | only a person | OwnPages |
| `connect_with_key` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `get_my_calendar` | Reads | `CanSomewhere(TasksEdit)` | only a person | OwnPages |
| `set_my_work_hours` | Draft | `CanSomewhere(TasksEdit)` | only a person | OwnPages |
| `disconnect_app` | Access | `AnyOf([Strong(Can(ConnectionsEdit, Company)), CanSomewhere(TasksEdit)])` | only a person | OwnPages |
| `set_sign_in_provider` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `remove_sign_in_provider` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `get_desk` | Reads | `Public` | only a person | OwnPages |
| `unlock_desk` | Change | `Public` | only a person | OwnPages |
| `stay_at_desk` | Change | `SignedIn` | only a person | OwnPages |
| `set_desk_pin` | Access | `Strong(CanSomewhere(BookingsEdit))` | only a person | OwnPages |
| `remove_desk_pin` | Access | `SignedIn` | only a person | OwnPages |
| `list_desk_computers` | Reads | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `register_desk_computer` | Access | `Strong(Can(TeamEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `change_desk_computer` | Access | `Fresh(Can(TeamEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `open_desk_computer` | Access | `Fresh(Can(TeamEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `end_desk_computer` | Access | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `list_sites` | Reads | `Can(CompanyEdit, Company)` | ReadStudio | OwnPages |
| `start_site_sign_in` | ReachesPeople | `Public` | only a person | StudioSites |
| `finish_site_sign_in` | Change | `Public` | only a person | StudioSites |
| `renew_site_session` | Change | `Public` | only a person | StudioSites |
| `get_site_visitor` | Reads | `SignedIn` | only a person | StudioSites |
| `end_site_session` | Change | `Public` | only a person | StudioSites |
| `get_site_here` | Reads | `Public` | only a person | StudioSites |
| `get_site_facts` | Reads | `Public` | ReadPublic | StudioSites |
| `get_snapshot` | Reads | `Public` | ReadPublic | StudioSites |
| `get_site_sign_in_asked` | Reads | `Public` | only a person | OwnPages |
| `get_openid_asked` | Reads | `Public` | only a person | OwnPages |
| `allow_openid` | Access | `SignedIn` | only a person | OwnPages |
| `get_openid_sign_out` | Reads | `Public` | only a person | OwnPages |
| `allow_site_sign_in` | Access | `SignedIn` | only a person | OwnPages |
| `end_my_site_session` | Access | `SignedIn` | only a person | OwnPages |
| `create_site` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `change_site` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `remove_site` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `create_site_key` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `end_site_key` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `set_site_build` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_webhooks` | Reads | `Can(CompanyEdit, Company)` | ReadStudio | OwnPages |
| `list_events` | Reads | `Can(CompanyEdit, Company)` | ReadPeople | OwnPages |
| `add_webhook` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `replace_webhook_secret` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `resume_webhook` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `remove_webhook` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_team` | Reads | `Can(RolesEdit, Company)` | only a person | OwnPages |
| `list_roles` | Reads | `Can(RolesEdit, Company)` | only a person | OwnPages |
| `create_role` | Access | `Strong(Can(RolesEdit, Company))` | only a person | OwnPages |
| `change_role` | Access | `Strong(Can(RolesEdit, Company))` | only a person | OwnPages |
| `archive_role` | Access | `Strong(Can(RolesEdit, Company))` | only a person | OwnPages |
| `give_role` | Access | `Strong(Can(RolesEdit, Company))` | only a person | OwnPages |
| `take_role` | Access | `Strong(Can(RolesEdit, Company))` | only a person | OwnPages |
| `list_client_levels` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `create_client_level` | Change | `Can(CompanyEdit, Company)` | EditPeople | OwnPages |
| `rename_client_level` | Change | `Can(CompanyEdit, Company)` | EditPeople | OwnPages |
| `order_client_levels` | Change | `Can(CompanyEdit, Company)` | EditPeople | OwnPages |
| `archive_client_level` | ReachesPeople | `Can(CompanyEdit, Company)` | EditPeople | OwnPages |
| `give_client_level` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `end_client_level` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `list_studios` | Reads | `Public` | ReadPublic | StudioSites |
| `list_places` | Reads | `AnyOf([CanSomewhere(ScheduleView), AnyOf([CanSomewhere(SalesCreate), CanSomewhere(MoneyView), CanSomewhere(MoneyRefund)])])` | ReadStudio | OwnPages |
| `create_studio` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `change_studio` | ReachesPeople | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `open_studio` | ReachesPeople | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `close_studio` | ReachesPeople | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `create_location` | Change | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `change_location` | ReachesPeople | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `archive_location` | ReachesPeople | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `create_room` | Change | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `change_room` | Change | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `archive_room` | Change | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `list_services` | Reads | `Public` | ReadPublic | StudioSites |
| `create_service` | Change | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `change_service` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `archive_service` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_forms` | Reads | `Can(OfferEdit, Company)` | ReadStudio | OwnPages |
| `create_form` | Change | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `change_form` | Change | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `publish_form` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `set_form_services` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `archive_form` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_for_sale` | Reads | `Public` | ReadPublic | StudioSites |
| `list_at_desk` | Reads | `Can(SalesCreate, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `list_products` | Reads | `AnyOf([Can(OfferEdit, Company), Can(MoneyEdit, Company)])` | ReadStudio | OwnPages |
| `create_product` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `change_product` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `archive_product` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `set_price` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `end_price` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_discounts` | Reads | `Can(OfferEdit, Company)` | ReadStudio | OwnPages |
| `create_discount` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `change_discount` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_tax_rates` | Reads | `AnyOf([Can(OfferEdit, Company), Can(MoneyEdit, Company)])` | ReadStudio | OwnPages |
| `add_tax_rate` | Money | `Can(MoneyEdit, Company)` | only a person | OwnPages |
| `end_tax_rate` | Money | `Can(MoneyEdit, Company)` | only a person | OwnPages |
| `list_card_accounts` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `list_connections` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `money_statement` | Reads | `Can(MoneyView, Company)` | ReadMoney | OwnPages |
| `month_report` | Reads | `Can(MoneyView, Company)` | ReadMoney | OwnPages |
| `list_journal` | Reads | `Can(MoneyView, Company)` | ReadMoney | OwnPages |
| `list_expenses` | Reads | `Can(MoneyView, Company)` | ReadMoney | OwnPages |
| `add_expense` | Money | `Can(MoneyEdit, Company)` | only a person | OwnPages |
| `remove_expense` | Money | `Can(MoneyEdit, Company)` | only a person | OwnPages |
| `close_month` | Money | `Can(MoneyEdit, Company)` | only a person | OwnPages |
| `list_payouts` | Reads | `Can(MoneyView, Company)` | ReadMoney | OwnPages |
| `get_cash_drawer` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | only a person | OwnPages |
| `count_cash` | Money | `Can(SalesCreate, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `list_videos` | Reads | `Public` | ReadPublic | StudioSites |
| `watch_video` | Reads | `Public` | only a person | StudioSites |
| `list_office_videos` | Reads | `Can(OfferEdit, Company)` | ReadPeople | OwnPages |
| `start_video` | Change | `Can(OfferEdit, Company)` | only a person | OwnPages |
| `check_videos` | Draft | `Can(OfferEdit, Company)` | only a person | OwnPages |
| `change_video` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `set_usual_video_access` | Change | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `bring_in_videos` | Access | `Can(OfferEdit, Company)` | only a person | OwnPages |
| `remove_video` | Access | `Can(OfferEdit, Company)` | only a person | OwnPages |
| `list_webinars` | Reads | `Public` | ReadPublic | StudioSites |
| `sign_up_for_webinar` | ReachesPeople | `Public` | only a person | StudioSites |
| `enter_live` | Change | `Public` | only a person | OwnPages |
| `say_host_is_here` | Change | `Public` | only a person | OwnPages |
| `leave_webinar` | Change | `Public` | only a person | OwnPages |
| `claim_live_gift` | ReachesPeople | `Public` | only a person | OwnPages |
| `invite_to_meeting` | ReachesPeople | `Public` | only a person | OwnPages |
| `report_live_trouble` | Change | `Public` | only a person | OwnPages |
| `list_office_live` | Reads | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `get_live_guests` | Reads | `Can(PeopleView, Studio(stu_00000000010000000000000000))` | ReadPeople | OwnPages |
| `plan_live` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_live` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `stop_live` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `list_people` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `get_person` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `create_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `change_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `archive_person` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `restore_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `add_contact` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `remove_contact` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `let_client_in` | Access | `Fresh(CanSomewhere(PeopleEdit))` | only a person | OwnPages |
| `make_main_contact` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `set_guardian` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `remove_guardian` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `list_tags` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `create_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `change_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `archive_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `tag_person` | Draft | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `get_client_history` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `list_notes` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadPeople | OwnPages |
| `list_doubles` | Reads | `CanSomewhere(PeopleEdit)` | ReadPeople | OwnPages |
| `compare_records` | Reads | `CanSomewhere(PeopleEdit)` | ReadPeople | OwnPages |
| `join_records` | Access | `Fresh(CanSomewhere(PeopleEdit))` | EditPeople | OwnPages |
| `keep_apart` | Draft | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `look_at_erasure` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `erase_person` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_erasures` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `write_note` | Draft | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | EditPeople | OwnPages |
| `change_note` | Draft | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | EditPeople | OwnPages |
| `remove_note` | Change | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | EditPeople | OwnPages |
| `untag_person` | Draft | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `list_accounts` | Reads | `CanSomewhere(PeopleEdit)` | only a person | OwnPages |
| `get_account` | Reads | `CanSomewhere(PeopleEdit)` | only a person | OwnPages |
| `sign_out_person` | Access | `Fresh(CanSomewhere(PeopleEdit))` | only a person | OwnPages |
| `block_sign_in` | Access | `Fresh(CanSomewhere(PeopleEdit))` | only a person | OwnPages |
| `allow_sign_in` | Access | `Fresh(CanSomewhere(PeopleEdit))` | only a person | OwnPages |
| `reset_second_factor` | Access | `Strong(CanSomewhere(PeopleEdit))` | only a person | OwnPages |
| `marketing_calendar` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `list_networks` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `list_channels` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_channel` | Draft | `Can(MarketingEdit, Company)` | Draft | OwnPages |
| `change_channel` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `set_posting_times` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `archive_channel` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `list_marketing_plans` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_marketing_plan` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_marketing_plan` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `archive_marketing_plan` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `list_ideas` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_idea` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_idea` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `archive_idea` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `list_posts` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_posts` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_post` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `ask_post_approval` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `approve_post` | ReachesPeople | `CanSomewhere(MarketingApprove)` | Publish | OwnPages |
| `send_post_back` | Draft | `CanSomewhere(MarketingApprove)` | Draft | OwnPages |
| `move_post` | ReachesPeople | `CanSomewhere(MarketingEdit)` | Publish | OwnPages |
| `cancel_post` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `mark_posted` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `list_text_accounts` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `connect_texts` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `check_texts` | Change | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `set_text_limit` | Change | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `disconnect_texts` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `get_my_texts` | Reads | `SignedIn` | only a person | OwnPages |
| `set_my_texts` | Change | `SignedIn` | only a person | OwnPages |
| `get_my_consents` | Reads | `SignedIn` | only a person | OwnPages |
| `set_my_consents` | Change | `SignedIn` | only a person | OwnPages |
| `stop_marketing` | Change | `Public` | only a person | OwnPages |
| `pause_we_miss_you` | Change | `Public` | only a person | OwnPages |
| `look_at_letter` | Reads | `Public` | only a person | OwnPages |
| `answer_letter` | Change | `Public` | only a person | OwnPages |
| `take_letter_offer` | Change | `Public` | only a person | OwnPages |
| `set_letter_language` | Change | `Public` | only a person | OwnPages |
| `list_answers` | Reads | `CanSomewhere(PeopleView)` | only a person | OwnPages |
| `set_we_miss_you` | Change | `SignedIn` | only a person | OwnPages |
| `get_person_consents` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `set_person_consents` | Change | `CanSomewhere(PeopleEdit)` | only a person | OwnPages |
| `list_auto_emails` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `count_auto_email` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `list_campaigns` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `count_audience` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_campaign` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_campaign` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `schedule_campaign` | ReachesPeople | `CanSomewhere(MarketingApprove)` | SendMessages | OwnPages |
| `cancel_campaign` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `test_campaign` | Change | `CanSomewhere(MarketingEdit)` | only a person | OwnPages |
| `change_auto_email` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `turn_auto_email` | ReachesPeople | `CanSomewhere(MarketingApprove)` | only a person | OwnPages |
| `test_auto_email` | Change | `CanSomewhere(MarketingEdit)` | only a person | OwnPages |
| `list_media` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `change_media` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `remove_media` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `start_clip` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `plan_result` | Reads | `CanSomewhere(MarketingEdit)` | ReadMoney | OwnPages |
| `note_arrival` | Draft | `SignedIn` | only a person | StudioSites |
| `list_marketing_codes` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `code_results` | Reads | `CanSomewhere(MarketingEdit)` | ReadMoney | OwnPages |
| `set_plan_of_code` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `referral_results` | Reads | `CanSomewhere(MarketingEdit)` | ReadMoney | OwnPages |
| `set_referral_offer` | Money | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_short_links` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_short_link` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_short_link` | ReachesPeople | `CanSomewhere(MarketingEdit)` | Publish | OwnPages |
| `list_feeds` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `list_feed_posts` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_feed` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_feed` | ReachesPeople | `CanSomewhere(MarketingEdit)` | Publish | OwnPages |
| `hide_feed_post` | ReachesPeople | `CanSomewhere(MarketingEdit)` | Publish | OwnPages |
| `remove_feed` | ReachesPeople | `CanSomewhere(MarketingEdit)` | Publish | OwnPages |
| `show_feed` | Reads | `Public` | ReadPublic | StudioSites |
| `list_experiments` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `foresee_experiment` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_experiment` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `change_experiment` | Draft | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `start_experiment` | ReachesPeople | `CanSomewhere(MarketingApprove)` | Publish | OwnPages |
| `pause_experiment` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `decide_experiment` | ReachesPeople | `CanSomewhere(MarketingApprove)` | Publish | OwnPages |
| `cancel_experiment` | Change | `CanSomewhere(MarketingEdit)` | Draft | OwnPages |
| `choose_version` | Reads | `Public` | ReadPublic | StudioSites |
| `note_version_seen` | Draft | `Public` | only a person | StudioSites |
| `note_goal_reached` | Draft | `Public` | only a person | StudioSites |
| `list_flags` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_flag` | ReachesPeople | `CanSomewhere(MarketingApprove)` | EditSite | OwnPages |
| `change_flag` | Change | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `set_flag` | ReachesPeople | `CanSomewhere(MarketingApprove)` | EditSite | OwnPages |
| `set_flag_state` | ReachesPeople | `CanSomewhere(MarketingApprove)` | EditSite | OwnPages |
| `get_flag_history` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `try_flags` | Reads | `CanSomewhere(MarketingEdit)` | ReadPeople | OwnPages |
| `list_flag_segments` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `save_flag_segment` | ReachesPeople | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `list_in_segment` | ReachesPeople | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `get_segment_keys` | Reads | `CanSomewhere(MarketingEdit)` | ReadPeople | OwnPages |
| `remove_flag_segment` | ReachesPeople | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `evaluate_flags` | Reads | `Public` | ReadPublic | StudioSites |
| `get_flag_rules` | Reads | `Public` | only a person | StudioSites |
| `list_flag_plans` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `plan_flag_change` | Change | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `approve_flag_plan` | ReachesPeople | `CanSomewhere(MarketingApprove)` | only a person | OwnPages |
| `cancel_flag_plan` | Change | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `list_metrics` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_metric` | Draft | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `change_metric` | Change | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `list_flag_tests` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `get_flag_test_results` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_flag_test` | Draft | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `change_flag_test` | Draft | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `start_flag_test` | Change | `CanSomewhere(MarketingEdit)` | EditSite | OwnPages |
| `stop_flag_test` | ReachesPeople | `CanSomewhere(MarketingApprove)` | EditSite | OwnPages |
| `note_flag_seen` | Draft | `Public` | only a person | StudioSites |
| `track_flag_event` | Draft | `Public` | only a person | StudioSites |
| `list_flag_test_visitors` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `note_flags_shown` | Draft | `Public` | only a person | StudioSites |
| `get_flag_use` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `list_flag_triggers` | Reads | `CanSomewhere(MarketingEdit)` | ReadStudio | OwnPages |
| `create_flag_trigger` | Access | `CanSomewhere(MarketingApprove)` | only a person | OwnPages |
| `remove_flag_trigger` | Access | `CanSomewhere(MarketingApprove)` | only a person | OwnPages |
| `get_board` | Reads | `Can(TasksEdit, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `get_week_plan` | Reads | `AnyOf([Can(TasksEdit, Studio(stu_00000000010000000000000000)), Can(TeamView, Studio(stu_00000000010000000000000000))])` | ReadStudio | OwnPages |
| `get_my_board_emails` | Reads | `CanSomewhere(TasksEdit)` | only a person | OwnPages |
| `get_task` | Reads | `CanSomewhere(TasksEdit)` | ReadStudio | OwnPages |
| `list_closed_tasks` | Reads | `Can(TasksEdit, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `create_task` | Draft | `Can(TasksEdit, Studio(stu_00000000010000000000000000))` | Draft | OwnPages |
| `change_task` | Draft | `CanSomewhere(TasksEdit)` | Draft | OwnPages |
| `move_task` | Draft | `CanSomewhere(TasksEdit)` | Draft | OwnPages |
| `postpone_task` | Draft | `CanSomewhere(TasksEdit)` | Draft | OwnPages |
| `set_my_board_emails` | Change | `CanSomewhere(TasksEdit)` | only a person | OwnPages |
| `comment_on_task` | Draft | `CanSomewhere(TasksEdit)` | Draft | OwnPages |
| `create_project` | Draft | `Can(TasksEdit, Studio(stu_00000000010000000000000000))` | Draft | OwnPages |
| `change_project` | Draft | `CanSomewhere(TasksEdit)` | Draft | OwnPages |
| `set_up_board` | Draft | `Can(TasksApprove, Company)` | Draft | OwnPages |
| `get_time_card` | Reads | `AnyOf([Can(TasksEdit, Studio(stu_00000000010000000000000000)), Can(TeamView, Studio(stu_00000000010000000000000000))])` | ReadStudio | OwnPages |
| `list_time_cards` | Reads | `Can(TeamView, Studio(stu_00000000010000000000000000))` | ReadMoney | OwnPages |
| `get_pay_hours` | Reads | `Can(TeamView, Studio(stu_00000000010000000000000000))` | ReadMoney | OwnPages |
| `save_time_line` | Draft | `AnyOf([Can(TasksEdit, Studio(stu_00000000010000000000000000)), Can(TeamEdit, Studio(stu_00000000010000000000000000))])` | Draft | OwnPages |
| `remove_time_line` | Draft | `AnyOf([CanSomewhere(TasksEdit), CanSomewhere(TeamEdit)])` | Draft | OwnPages |
| `send_week` | Change | `AnyOf([Can(TasksEdit, Studio(stu_00000000010000000000000000)), Can(TeamEdit, Studio(stu_00000000010000000000000000))])` | Draft | OwnPages |
| `approve_week` | Money | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `give_back_week` | Money | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `set_hour_limits` | Money | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `set_pay_period` | Money | `Can(TeamEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `attendance_report` | Reads | `CanSomewhere(ReportsView)` | ReadStudio | OwnPages |
| `retention_report` | Reads | `CanSomewhere(ReportsView)` | ReadStudio | OwnPages |
| `report_people` | Reads | `CanSomewhere(ReportsView)` | ReadPeople | OwnPages |
| `sales_report` | Reads | `CanSomewhere(MoneyView)` | ReadMoney | OwnPages |
| `report_orders` | Reads | `CanSomewhere(MoneyView)` | ReadMoney | OwnPages |
| `get_my_report_email` | Reads | `CanSomewhere(ReportsView)` | ReadStudio | OwnPages |
| `set_my_report_email` | Change | `CanSomewhere(ReportsView)` | only a person | OwnPages |
| `list_pay` | Reads | `Can(PayView, Studio(stu_00000000010000000000000000))` | ReadMoney | OwnPages |
| `get_pay_statement` | Reads | `Can(PayView, Studio(stu_00000000010000000000000000))` | ReadMoney | OwnPages |
| `get_my_pay` | Reads | `SignedIn` | ReadMoney | OwnPages |
| `list_pay_terms` | Reads | `Can(PayView, Studio(stu_00000000010000000000000000))` | ReadMoney | OwnPages |
| `agree_pay` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `end_pay_terms` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `add_pay_extra` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `remove_pay_extra` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `hold_pay` | Money | `Can(PayEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `release_pay` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `mark_pay_paid` | Money | `Strong(Can(PayEdit, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `list_instructors` | Reads | `Public` | ReadPublic | StudioSites |
| `list_staff` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `set_instructor` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `get_schedule` | Reads | `Public` | ReadPublic | StudioSites |
| `get_office_schedule` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `create_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `open_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `cancel_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `list_substitutions` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadStudio | OwnPages |
| `ask_for_substitute` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | EditSchedule | OwnPages |
| `answer_substitute` | ReachesPeople | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `decide_substitute` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `stop_substitute` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | EditSchedule | OwnPages |
| `get_substitute_rules` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `set_substitute_rules` | Change | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `get_desk_rules` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(PassesAdjust, Studio(stu_00000000010000000000000000))])` | ReadStudio | OwnPages |
| `set_desk_rules` | Money | `Can(PassesAdjust, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `list_teachers` | Reads | `CanSomewhere(ScheduleView)` | ReadStudio | OwnPages |
| `set_service_teachers` | Change | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `list_courses` | Reads | `Public` | ReadPublic | StudioSites |
| `list_course_runs` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `list_course_people` | Reads | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | ReadPeople | OwnPages |
| `create_course_run` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_course_run` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `add_course_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `open_course_run` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `cancel_course_run` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `leave_course` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `list_series` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `get_series_reach` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `create_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `end_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `get_booking_options` | Reads | `SignedIn` | MySchedule | StudioSites |
| `get_fee_terms` | Reads | `SignedIn` | MySchedule | StudioSites |
| `get_late_cost` | Reads | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | ReadPeople | OwnPages |
| `book_session` | Change | `SignedIn` | BookForMe | StudioSites |
| `cancel_booking` | Change | `SignedIn` | BookForMe | StudioSites |
| `list_classes_to_change_to` | Reads | `SignedIn` | MySchedule | StudioSites |
| `change_class` | Change | `SignedIn` | BookForMe | StudioSites |
| `get_my_arrival` | Reads | `SignedIn` | only a person | OwnPages |
| `check_myself_in` | Change | `SignedIn` | only a person | OwnPages |
| `get_my_family` | Reads | `SignedIn` | MySchedule | StudioSites |
| `list_my_photos` | Reads | `SignedIn` | only a person | OwnPages |
| `remove_my_photo` | Change | `SignedIn` | only a person | OwnPages |
| `remove_photo` | Change | `CanSomewhere(PeopleEdit)` | only a person | OwnPages |
| `get_my_reminders` | Reads | `SignedIn` | MySchedule | StudioSites |
| `set_my_reminders` | Change | `SignedIn` | only a person | StudioSites |
| `list_my_bookings` | Reads | `SignedIn` | MySchedule | StudioSites |
| `list_my_passes` | Reads | `SignedIn` | MySchedule | StudioSites |
| `get_roster` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadPeople | OwnPages |
| `find_at_desk` | Reads | `Can(PeopleView, Studio(stu_00000000010000000000000000))` | ReadPeople | OwnPages |
| `book_for_client` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `cancel_for_client` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `change_class_for_client` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `check_in` | Change | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `undo_check_in` | Change | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `mark_no_show` | Change | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `forgive_booking` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `use_pass` | ReachesPeople | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | BookForPeople | OwnPages |
| `list_client_bookings` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `list_client_passes` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `give_pass` | Money | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `change_pass_visits` | Money | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `set_pass_end` | Money | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `freeze_pass` | ReachesPeople | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `unfreeze_pass` | ReachesPeople | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `end_pass` | Money | `CanSomewhere(PassesAdjust)` | EditPeople | OwnPages |
| `list_my_orders` | Reads | `SignedIn` | only a person | StudioSites |
| `list_my_credit` | Reads | `SignedIn` | only a person | StudioSites |
| `my_referrals` | Reads | `SignedIn` | only a person | StudioSites |
| `start_referring` | Change | `SignedIn` | only a person | StudioSites |
| `list_sales` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | ReadMoney | OwnPages |
| `get_sales_days` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | ReadMoney | OwnPages |
| `list_unfinished_sales` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | ReadMoney | OwnPages |
| `get_order` | Reads | `AnyOf([CanSomewhere(SalesCreate), CanSomewhere(MoneyView), CanSomewhere(MoneyRefund)])` | ReadMoney | OwnPages |
| `list_client_orders` | Reads | `AnyOf([CanSomewhere(SalesCreate), CanSomewhere(MoneyView), CanSomewhere(MoneyRefund)])` | ReadMoney | OwnPages |
| `list_client_credit` | Reads | `AnyOf([CanSomewhere(SalesCreate), CanSomewhere(MoneyView), CanSomewhere(MoneyRefund)])` | ReadMoney | OwnPages |
| `list_owed` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | ReadMoney | OwnPages |
| `list_my_bills` | Reads | `SignedIn` | only a person | StudioSites |
| `list_client_memberships` | Reads | `CanSomewhere(PeopleView)` | ReadMoney | OwnPages |
| `list_my_memberships` | Reads | `SignedIn` | only a person | StudioSites |
| `start_sale` | Draft | `Can(SalesCreate, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `pay_sale` | Money | `CanSomewhere(SalesCreate)` | only a person | OwnPages |
| `start_checkout` | Money | `SignedIn` | only a person | StudioSites |
| `get_card_form` | Reads | `SignedIn` | only a person | OwnPages |
| `show_payment_box` | Reads | `Public` | only a person | OwnPages |
| `start_saved_card` | ReachesPeople | `Public` | only a person | OwnPages |
| `open_saved_cards` | Change | `Public` | only a person | OwnPages |
| `pay_in_box` | Money | `Public` | only a person | OwnPages |
| `go_on_in_box` | Change | `Public` | only a person | OwnPages |
| `check_checkout` | Change | `SignedIn` | only a person | StudioSites |
| `leave_checkout` | Change | `SignedIn` | only a person | StudioSites |
| `list_my_cards` | Reads | `SignedIn` | only a person | OwnPages |
| `get_save_card_form` | Reads | `SignedIn` | only a person | OwnPages |
| `check_my_cards` | Money | `SignedIn` | only a person | OwnPages |
| `use_my_card` | Money | `SignedIn` | only a person | OwnPages |
| `remove_my_card` | Money | `SignedIn` | only a person | OwnPages |
| `pay_my_bill` | Money | `SignedIn` | only a person | StudioSites |
| `drop_sale` | Draft | `CanSomewhere(SalesCreate)` | only a person | OwnPages |
| `list_desk_readers` | Reads | `Can(SalesCreate, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `pay_at_reader` | Money | `CanSomewhere(SalesCreate)` | only a person | OwnPages |
| `check_reader` | Change | `CanSomewhere(SalesCreate)` | only a person | OwnPages |
| `stop_reader` | Change | `CanSomewhere(SalesCreate)` | only a person | OwnPages |
| `refund_order` | Money | `Strong(CanSomewhere(MoneyRefund))` | only a person | OwnPages |
| `settle_dispute` | Money | `Strong(CanSomewhere(MoneyRefund))` | only a person | OwnPages |
| `change_credit` | Money | `Strong(Can(MoneyRefund, Studio(stu_00000000010000000000000000)))` | only a person | OwnPages |
| `get_gift_card_code` | Reads | `SignedIn` | only a person | OwnPages |
| `use_gift_card` | Money | `SignedIn` | only a person | OwnPages |
| `use_gift_card_for_client` | Money | `Can(SalesCreate, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `list_unused_money` | Reads | `AnyOf([Can(SalesCreate, Studio(stu_00000000010000000000000000)), Can(MoneyView, Studio(stu_00000000010000000000000000)), Can(MoneyRefund, Studio(stu_00000000010000000000000000))])` | ReadMoney | OwnPages |
| `note_money_returned` | Money | `Strong(CanSomewhere(MoneyRefund))` | only a person | OwnPages |
| `freeze_membership` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `freeze_my_membership` | Money | `SignedIn` | only a person | OwnPages |
| `unfreeze_membership` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `unfreeze_my_membership` | Money | `SignedIn` | only a person | OwnPages |
| `end_membership` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `end_my_membership` | Money | `SignedIn` | only a person | OwnPages |
| `keep_membership` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `keep_my_membership` | Money | `SignedIn` | only a person | OwnPages |
| `resume_billing` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `waive_period` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `let_bill_go` | Money | `CanSomewhere(PassesAdjust)` | only a person | OwnPages |
| `get_booking_rules` | Reads | `Public` | ReadPublic | StudioSites |
| `set_booking_rules` | ReachesPeople | `Can(OfferEdit, Studio(stu_00000000010000000000000000))` | EditOffer | OwnPages |
| `go_live` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_appointment_options` | Reads | `Public` | ReadPublic | StudioSites |
| `list_free_times` | Reads | `Public` | ReadPublic | StudioSites |
| `book_appointment` | Change | `SignedIn` | BookForMe | StudioSites |
| `move_appointment` | Change | `SignedIn` | BookForMe | StudioSites |
| `book_appointment_for_client` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Own(per_00000000010000000000000000)])` | BookForPeople | OwnPages |
| `move_appointment_for_client` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `list_office_options` | Reads | `CanSomewhere(ScheduleView)` | ReadStudio | OwnPages |
| `create_appointment_option` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `change_appointment_option` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `archive_appointment_option` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `get_bookable_hours` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `set_bookable_hours` | ReachesPeople | `AnyOf([Can(ScheduleEdit, Studio(stu_00000000010000000000000000)), Own(per_00000000010000000000000000)])` | EditSchedule | OwnPages |
| `set_time_rules` | ReachesPeople | `AnyOf([Can(ScheduleEdit, Studio(stu_00000000010000000000000000)), Own(per_00000000010000000000000000)])` | EditSchedule | OwnPages |
| `request_appointment` | Change | `SignedIn` | BookForMe | StudioSites |
| `list_my_requests` | Reads | `SignedIn` | MySchedule | StudioSites |
| `accept_offer` | Change | `SignedIn` | BookForMe | StudioSites |
| `withdraw_request` | Change | `SignedIn` | BookForMe | StudioSites |
| `list_open_requests` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadPeople | OwnPages |
| `answer_request` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `list_my_standing_times` | Reads | `SignedIn` | MySchedule | StudioSites |
| `list_standing_times` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadPeople | OwnPages |
| `start_standing_time` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Own(per_00000000010000000000000000)])` | BookForPeople | OwnPages |
| `end_standing_time` | ReachesPeople | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `list_my_places` | Reads | `SignedIn` | only a person | OwnPages |
| `add_my_place` | Change | `SignedIn` | only a person | OwnPages |
| `remove_my_place` | Change | `SignedIn` | only a person | OwnPages |
| `list_client_places` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | ReadPeople | OwnPages |
| `add_client_place` | Change | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `remove_client_place` | Change | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `set_travel_time` | Change | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | BookForPeople | OwnPages |
| `get_visit_address` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | only a person | OwnPages |
| `list_my_forms` | Reads | `SignedIn` | only a person | OwnPages |
| `get_my_form` | Reads | `SignedIn` | only a person | OwnPages |
| `sign_form` | Change | `SignedIn` | only a person | OwnPages |
| `list_client_forms` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | only a person | OwnPages |
| `get_client_form` | Reads | `AnyOf([Can(BookingsEdit, Studio(stu_00000000010000000000000000)), Can(ScheduleView, Studio(stu_00000000010000000000000000))])` | only a person | OwnPages |
| `note_paper_form` | Change | `Can(BookingsEdit, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `remove_form_scan` | Change | `Can(PeopleSensitive, Studio(stu_00000000010000000000000000))` | only a person | OwnPages |
| `propose_changes` | Draft | `SignedIn` | Draft | OwnPages |
| `preview_changes` | Draft | `SignedIn` | Draft | OwnPages |
| `list_change_sets` | Reads | `SignedIn` | Draft | OwnPages |
| `get_change_set` | Reads | `SignedIn` | Draft | OwnPages |
| `apply_changes` | Draft | `SignedIn` | Draft | OwnPages |
| `refuse_changes` | Draft | `SignedIn` | Draft | OwnPages |
| `get_access_asked` | Reads | `SignedIn` | only a person | OwnPages |
| `allow_agent` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `list_grants` | Reads | `SignedIn` | only a person | OwnPages |
| `end_grant` | Access | `SignedIn` | only a person | OwnPages |
| `stop_agents` | Access | `SignedIn` | only a person | OwnPages |
| `create_api_key` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_programs` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `add_program` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `remove_program` | Access | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `get_health` | Reads | `Can(UpkeepAct, Company)` | only a person | OwnPages |
| `list_backups` | Reads | `Can(UpkeepAct, Company)` | only a person | OwnPages |
| `compare_backup` | Reads | `Can(UpkeepAct, Company)` | only a person | OwnPages |
| `make_backup` | Change | `Strong(Can(UpkeepAct, Company))` | only a person | OwnPages |
| `try_backup` | Change | `Strong(Can(UpkeepAct, Company))` | only a person | OwnPages |
| `list_variables` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `save_variable` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `remove_variable` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `forget_deployment` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `make_test_key` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `remove_test_key` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `read_test_variables` | Draft | `Public` | only a person | OwnPages |
| `list_exports` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `read_export` | Reads | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `read_all_tables` | Reads | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `start_export` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `get_import` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `list_import_rows` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `get_practice` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `explain_difference` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_past_visits` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `start_import` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `connect_old_system` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `disconnect_old_system` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `hear_old_system` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `make_answer_key` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `end_answer_key` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `start_import_file` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `set_import_file` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `decide_import_names` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `run_import` | Money | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `cut_over` | Money | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `make_move_ticket` | Access | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `get_move` | Reads | `Can(CompanyEdit, Company)` | only a person | OwnPages |
| `end_move` | Access | `Can(CompanyEdit, Company)` | only a person | OwnPages |
