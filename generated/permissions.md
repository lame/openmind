# Who may do what

Made from the list of actions by `npm run gen`. What an action asks for is worked out from its example.

| Action | Risk | A person needs | An agent needs | Called from |
| --- | --- | --- | --- | --- |
| `get_instance` | Reads | `Public` | ReadPublic | StudioSites |
| `set_up` | Access | `Public` | only a person | OwnPages |
| `start_email_sign_in` | ReachesPeople | `Public` | only a person | StudioSites |
| `finish_email_sign_in` | Change | `Public` | only a person | StudioSites |
| `sign_in_with_password` | Change | `Public` | only a person | StudioSites |
| `start_passkey_sign_in` | Change | `Public` | only a person | OwnPages |
| `finish_passkey_sign_in` | Change | `Public` | only a person | OwnPages |
| `start_outside_sign_in` | Change | `Public` | only a person | OwnPages |
| `finish_outside_sign_in` | Change | `Public` | only a person | OwnPages |
| `start_confirm` | Change | `SignedIn` | only a person | OwnPages |
| `finish_second_step` | Change | `Public` | only a person | StudioSites |
| `set_password` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `start_authenticator` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `confirm_authenticator` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `list_passkeys` | Reads | `SignedIn` | only a person | OwnPages |
| `start_passkey` | Change | `Fresh(SignedIn)` | only a person | OwnPages |
| `finish_passkey` | Access | `Fresh(SignedIn)` | only a person | OwnPages |
| `remove_passkey` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `renew_recovery_codes` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `remove_authenticator` | Access | `Strong(SignedIn)` | only a person | OwnPages |
| `get_me` | Reads | `SignedIn` | only a person | StudioSites |
| `update_me` | Change | `SignedIn` | only a person | StudioSites |
| `list_sessions` | Reads | `SignedIn` | only a person | OwnPages |
| `end_session` | Access | `SignedIn` | only a person | OwnPages |
| `sign_out` | Change | `SignedIn` | only a person | StudioSites |
| `change_company` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
| `list_sign_in_providers` | Reads | `Can(ConnectionsEdit, Company)` | only a person | OwnPages |
| `set_sign_in_provider` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
| `remove_sign_in_provider` | Access | `Strong(Can(ConnectionsEdit, Company))` | only a person | OwnPages |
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
| `list_places` | Reads | `CanSomewhere(ScheduleView)` | ReadStudio | OwnPages |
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
| `list_people` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `get_person` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `create_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `change_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `archive_person` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `restore_person` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `add_contact` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `remove_contact` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `make_main_contact` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `set_guardian` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `remove_guardian` | ReachesPeople | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `list_tags` | Reads | `CanSomewhere(PeopleView)` | ReadPeople | OwnPages |
| `create_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `change_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `archive_tag` | Change | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `tag_person` | Draft | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `untag_person` | Draft | `CanSomewhere(PeopleEdit)` | EditPeople | OwnPages |
| `list_instructors` | Reads | `Public` | ReadPublic | StudioSites |
| `list_staff` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `set_instructor` | ReachesPeople | `Can(OfferEdit, Company)` | EditOffer | OwnPages |
| `get_schedule` | Reads | `Public` | ReadPublic | StudioSites |
| `get_office_schedule` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `create_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `open_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `cancel_session` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `list_series` | Reads | `Can(ScheduleView, Studio(stu_00000000010000000000000000))` | ReadStudio | OwnPages |
| `create_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `change_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
| `end_series` | ReachesPeople | `Can(ScheduleEdit, Studio(stu_00000000010000000000000000))` | EditSchedule | OwnPages |
