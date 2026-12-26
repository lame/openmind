# Who may do what

Made from the list of actions by `npm run gen`. What an action asks for is worked out from its example.

| Action | Risk | A person needs | An agent needs | Called from |
| --- | --- | --- | --- | --- |
| `get_instance` | Reads | `Public` | ReadPublic | StudioSites |
| `change_company` | Change | `Strong(Can(CompanyEdit, Company))` | only a person | OwnPages |
