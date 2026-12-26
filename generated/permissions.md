# Who may do what

Made from the list of actions by `npm run gen`. What an action asks for is worked out from its example.

| Action | Risk | A person needs | An agent needs | Called from |
| --- | --- | --- | --- | --- |
| `get_instance` | Reads | `Public` | ReadPublic | StudioSites |
| `set_up` | Access | `Public` | only a person | OwnPages |
| `start_email_sign_in` | ReachesPeople | `Public` | only a person | StudioSites |
| `finish_email_sign_in` | Change | `Public` | only a person | StudioSites |
| `get_me` | Reads | `SignedIn` | only a person | StudioSites |
| `update_me` | Change | `SignedIn` | only a person | StudioSites |
| `list_sessions` | Reads | `SignedIn` | only a person | OwnPages |
| `end_session` | Access | `SignedIn` | only a person | OwnPages |
| `sign_out` | Change | `SignedIn` | only a person | StudioSites |
| `change_company` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
