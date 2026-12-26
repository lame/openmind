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
