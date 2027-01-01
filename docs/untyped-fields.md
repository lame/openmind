# What is not checked while someone types

A form tells people what is wrong as soon as it is certain, from the types of the request in
`crates/contract` (section 7 of the design). Whatever does not do that has a name here with its reason, or
the commit is refused: `tools/gates/check-fields.ts` compares both ways. The server checks all of it in any case.

To take something off this list, give the field a type from `crates/contract/src/typed.rs`, run `npm run gen`,
and delete its name here.

## Fields of requests

`Type.field` as in `generated/openapi.json`. A `*` stands for any beginning or end. Amounts of money are not
here: they have a type of their own, and their fields are read exactly.

| Field | Why |
| --- | --- |
| `*.version`, `*.flag_version`, `*.edition` | Goes with what the page showed, so that nobody undoes what they did not see. Nobody types it |
| `By.*`, `Chosen.*`, `Clause.*`, `CreateFlagTest.rule_id`, `FlagStep.*`, `FlagTestPlan.*`, `ListInSegment.*`, `MetricCounting.*`, `Needed.*`, `Rule.*`, `Serve.*`, `Setting.*`, `Share.*`, `Step.minutes`, `StopFlagTest.keep`, `Variation.name` | Picked from a list that the page shows, or a name in the same setting of a flag. The server checks the flag as a whole |
| `ChangeShortLink.code`, `ForgetDeployment.name`, `OptionPlan.position`, `PlaceCardReader.known_as`, `ProposedChange.action`, `RequestAnswer.starts_at`, `RequestAppointment.times`, `SetInstructor.position`, `VariablePlace.name` | Picked from a list or a calendar that the page shows |
| `DecidedName.*`, `Layout.columns`, `Writing.country_code` | Read from the file that is brought in |
| `ApplyChanges.preview_hash`, `NoteArrival.*`, `NoteFlagSeen.*`, `NoteFlagsShown.shown`, `NoteGoalReached.visitor`, `NoteVersionSeen.visitor`, `PayInBox.robot_answer`, `PayWith.confirmation_token`, `SetSiteBuild.address`, `StartCheckout.site_data`, `StartVideo.*`, `TrackFlagEvent.*`, `Traits.key` | Sent by the page or by a website itself: nobody types it |
| `*.link`, `*.token`, `AnswerLetter.answer` | Comes with a link in an email |
| `FinishConnection.*`, `FinishOutsideSignIn.*`, `FinishSiteSignIn.*`, `GetAccessAsked.*`, `GetOpenIdAsked.*`, `GetSiteSignInAsked.*`, `RemoveProgram.client_id` | The words of OAuth and OpenID, from the address of the page |
| `FinishPasskey.authenticator_data`, `FinishPasskey.client_data`, `FinishPasskey.public_key`, `PasskeyProof.*`, `RemovePasskey.credential_id`, `SecondProof.authenticator_data`, `SecondProof.client_data`, `SecondProof.credential_id`, `SecondProof.signature` | Made by the device that holds the passkey |
| `ConnectCardAccount.*`, `ConnectOldSystem.password`, `ConnectTexts.secret`, `ConnectWithKey.key`, `HearOldSystem.key`, `ReadTestVariables.*`, `SaveVariable.value`, `ServiceSecret.*`, `SetSignInProvider.client_id` | A secret or a name from another service, pasted as it is. Only that service knows how it looks |
| `ConfirmAuthenticator.code`, `FinishEmailSignIn.code`, `FinishMyEmail.code`, `FinishPasskey.label`, `Owner.*`, `PasswordSignIn.*`, `SecondProof.code`, `SetPassword.password`, `SetUp.*`, `StartEmailSignIn.*`, `StartMyEmail.language`, `StartSiteSignIn.*` | Still to do in #195: how people sign in is being changed. The form says what is missing |
| `ContactAddress.*`, `CreatePerson.*`, `NoteContent.text`, `PersonDetails.*`, `SetLetterLanguage.language` | Still to do in #195: what is known about a client is being changed |
| `ChangeCredit.note`, `OpenSavedCards.code`, `PayWith.email`, `RefundOrder.reason`, `RuleSet.*`, `SaleDiscount.code`, `SetPassEnd.until`, `UseGiftCard.code`, `UseGiftCardForClient.code` | Still to do in #195: sales, credit, gift cards, passes and the rules of booking are being changed |
| `Answer.text`, `FormCopy.*`, `Question.key` | Still to do in #195: a form to sign is built and checked by its own questions |
| `AddProgram.*`, `AddWebhook.address`, `CreateApiKey.name`, `EnterLive.name` | Still to do in #195: agents, API keys, webhooks and the name in the live room |

## Fields that can be left out

An empty one is read as left out (`or_blank`), apart from these.

| Field | Why |
| --- | --- |
| `crates/contract/src/texts.rs phone` | Empty is not the same as left out there: whoever wants text messages has to give a number |

## Forms

Those that are not the shared form with a `check`.

| File | Why |
| --- | --- |
| `web/src/box/saved-card.tsx`, `web/src/features/account/news.tsx`, `web/src/features/board/left-over.tsx`, `web/src/features/board/suggested.tsx`, `web/src/live/after.tsx` | Only boxes to tick and lists to pick from, so nothing can be wrong |
| `web/src/live/background-part.tsx` | Only a button that closes it |
| `web/src/parts/person-picker.tsx` | One line to search with. Any words will do |
| `web/src/live/invite-part.tsx`, `web/src/live/screens.tsx` | In the live room, with its own look and texts. They use `useLive` or `isLike`, as the shared form does |
| `web/src/box/box.tsx`, `web/src/parts/gift-cards.tsx` | Still to do in #195: gift cards and the payment box are being changed |
