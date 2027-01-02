// Made by `npm run gen`. Do not edit.
import { kinds } from './kinds/generated.ts';
import type { Rules } from './rules.ts';

export const rules: Rules = { kinds, ...{
 "shared": {
  "AcceptOffer": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "AddClientPlace": {
   "is": "fields",
   "of": {
    "address": {
     "is": "lines",
     "least": 1,
     "most": 500
    },
    "label": {
     "is": "line",
     "least": 1,
     "most": 60
    },
    "travel_minutes": {
     "is": "whole",
     "least": 0,
     "most": 240
    }
   }
  },
  "AddContact": {
   "is": "fields",
   "of": {
    "address": {
     "is": "shared",
     "name": "ContactAddress"
    }
   }
  },
  "AddCourseSession": {
   "is": "fields",
   "of": {
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    }
   }
  },
  "AddExpense": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "note": {
     "is": "line",
     "most": 300
    },
    "payee": {
     "is": "line",
     "least": 1,
     "most": 100
    }
   }
  },
  "AddMyPlace": {
   "is": "fields",
   "of": {
    "address": {
     "is": "lines",
     "least": 1,
     "most": 500
    },
    "label": {
     "is": "line",
     "least": 1,
     "most": 60
    }
   }
  },
  "AddPayExtra": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "label": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "AddProgram": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "redirect_uris": {
     "is": "list",
     "of": {
      "is": "line",
      "least": 1,
      "most": 500
     }
    }
   }
  },
  "AddTaxRate": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "rate_millionths": {
     "is": "whole",
     "least": 0,
     "most": 1000000
    }
   }
  },
  "AddWebhook": {
   "is": "fields",
   "of": {
    "address": {
     "is": "kind",
     "kind": "web_address"
    }
   }
  },
  "Address": {
   "is": "fields",
   "of": {
    "city": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "country": {
     "is": "kind",
     "kind": "country"
    },
    "lines": {
     "is": "list",
     "of": {
      "is": "line",
      "most": 120
     }
    },
    "postal_code": {
     "is": "line",
     "most": 80
    },
    "region": {
     "is": "line",
     "most": 80
    }
   }
  },
  "AgreePay": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "terms": {
     "is": "shared",
     "name": "PayTerms"
    }
   }
  },
  "AgreedFees": {
   "is": "fields",
   "of": {
    "late_cancel": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "no_show": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "AllowAgent": {
   "is": "fields",
   "of": {
    "days": {
     "is": "whole",
     "least": 1,
     "most": 365
    }
   }
  },
  "Answer": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "text": {
       "is": "text",
       "most": 2000
      },
      "type": {
       "is": "word",
       "word": "text"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "yes_no"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "option": {
       "is": "whole",
       "least": 0,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "one_of"
      }
     }
    }
   ]
  },
  "AnswerLetter": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 1000
    }
   }
  },
  "AnswerRequest": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 1000
    }
   }
  },
  "AnswerSubstitute": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Answers2": {
   "is": "map",
   "of": {
    "is": "shared",
    "name": "Answer"
   }
  },
  "ApprovePost": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "when": {
     "is": "shared",
     "name": "PostWhen"
    }
   }
  },
  "ApproveWeek": {
   "is": "fields",
   "of": {
    "monday": {
     "is": "kind",
     "kind": "day"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "AskApproval": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "when": {
     "is": "shared",
     "name": "PostWhen"
    }
   }
  },
  "AskForSubstitute": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 500
    }
   }
  },
  "Audience3": {
   "is": "fields",
   "of": {
    "away_for_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    },
    "first_visit_within_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    },
    "max_visits": {
     "is": "whole",
     "least": 0,
     "most": 10000
    },
    "max_visits_left": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "min_visits": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "pass_ends_within_days": {
     "is": "whole",
     "least": 0,
     "most": 3650
    },
    "visited_within_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    }
   }
  },
  "AutoLetter": {
   "is": "fields",
   "of": {
    "answers": {
     "is": "list",
     "of": {
      "is": "line",
      "least": 1,
      "most": 80
     }
    },
    "button": {
     "is": "line",
     "least": 1,
     "most": 60
    },
    "subject": {
     "is": "line",
     "least": 1,
     "most": 150
    },
    "text": {
     "is": "lines",
     "least": 1,
     "most": 10000
    }
   }
  },
  "AutoOffer": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "free_class"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "days": {
       "is": "whole",
       "least": 0,
       "most": 65535
      },
      "type": {
       "is": "word",
       "word": "more_days"
      }
     }
    }
   ]
  },
  "BillingInterval": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "weeks"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "months"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "years"
      }
     }
    }
   ]
  },
  "BlockSignIn": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "line",
     "least": 1,
     "most": 300
    }
   }
  },
  "Bonus": {
   "is": "fields",
   "of": {
    "above": {
     "is": "whole",
     "least": 0,
     "most": 65535
    },
    "each": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "BookAppointment": {
   "is": "fields",
   "of": {
    "agrees_to_fees": {
     "is": "shared",
     "name": "AgreedFees"
    },
    "starts_at": {
     "is": "kind",
     "kind": "moment"
    }
   }
  },
  "BookAppointmentForClient": {
   "is": "fields",
   "of": {
    "starts_at": {
     "is": "kind",
     "kind": "moment"
    }
   }
  },
  "BookSession": {
   "is": "fields",
   "of": {
    "agrees_to_fees": {
     "is": "shared",
     "name": "AgreedFees"
    }
   }
  },
  "Brand": {
   "is": "fields",
   "of": {
    "color": {
     "is": "kind",
     "kind": "color",
     "maybe": true
    }
   }
  },
  "CampaignLetter": {
   "is": "fields",
   "of": {
    "subject": {
     "is": "line",
     "least": 1,
     "most": 150
    },
    "text": {
     "is": "lines",
     "least": 1,
     "most": 10000
    }
   }
  },
  "CancelCampaign": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "CancelCourseRun": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "line",
     "most": 300
    }
   }
  },
  "CancelExperiment": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "CancelPost": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "CancelSession": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "line",
     "most": 300
    }
   }
  },
  "ChangeAppointmentOption": {
   "is": "fields",
   "of": {
    "option": {
     "is": "shared",
     "name": "OptionPlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeAutoEmail": {
   "is": "fields",
   "of": {
    "letters": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "AutoLetter"
     }
    },
    "link": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "number": {
     "is": "whole",
     "least": 0,
     "most": 65535
    },
    "offer": {
     "is": "shared",
     "name": "AutoOffer"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeCampaign": {
   "is": "fields",
   "of": {
    "audience": {
     "is": "shared",
     "name": "Audience3"
    },
    "letters": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "CampaignLetter"
     }
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeChannel": {
   "is": "fields",
   "of": {
    "link": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeClass": {
   "is": "fields",
   "of": {
    "agrees_to_fees": {
     "is": "shared",
     "name": "AgreedFees"
    }
   }
  },
  "ChangeCompany": {
   "is": "fields",
   "of": {
    "brand": {
     "is": "shared",
     "name": "Brand"
    },
    "default_language": {
     "is": "kind",
     "kind": "language"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeCourseRun": {
   "is": "fields",
   "of": {
    "join_until": {
     "is": "kind",
     "kind": "moment"
    },
    "places": {
     "is": "whole",
     "least": 1,
     "most": 4294967295
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeCredit": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "note": {
     "is": "line",
     "least": 1,
     "most": 300
    }
   }
  },
  "ChangeDeskComputer": {
   "is": "fields",
   "of": {
    "lock_minutes": {
     "is": "whole",
     "least": 5,
     "most": 60
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "ChangeDiscount": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "DiscountPlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeExperiment": {
   "is": "fields",
   "of": {
    "goal_days": {
     "is": "whole",
     "least": 1,
     "most": 60
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "slot": {
     "is": "kind",
     "kind": "slug"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "versions": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "VersionDraft"
     }
    }
   }
  },
  "ChangeFeed": {
   "is": "fields",
   "of": {
    "hashtag": {
     "is": "kind",
     "kind": "hashtag",
     "maybe": true
    },
    "most": {
     "is": "whole",
     "least": 1,
     "most": 24
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeFlag": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "tags": {
     "is": "list",
     "of": {
      "is": "line",
      "least": 1,
      "most": 40
     }
    },
    "variations": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "Variation"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeFlagTest": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "FlagTestPlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeForm": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "FormBody"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "valid_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeIdea": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 5000
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeLive": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "LivePlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeLocation": {
   "is": "fields",
   "of": {
    "address": {
     "is": "shared",
     "name": "Address"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeMarketingPlan": {
   "is": "fields",
   "of": {
    "first_day": {
     "is": "kind",
     "kind": "day"
    },
    "goal": {
     "is": "shared",
     "name": "PlanGoal"
    },
    "last_day": {
     "is": "kind",
     "kind": "day"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeMedia": {
   "is": "fields",
   "of": {
    "alt_text": {
     "is": "line",
     "most": 1000
    },
    "credit": {
     "is": "line",
     "most": 80
    },
    "tags": {
     "is": "list",
     "of": {
      "is": "line",
      "least": 1,
      "most": 40
     }
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeMetric": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeNote": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "NoteContent"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangePerson": {
   "is": "fields",
   "of": {
    "details": {
     "is": "shared",
     "name": "PersonDetails"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangePost": {
   "is": "fields",
   "of": {
    "body": {
     "is": "shared",
     "name": "PostBody"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeProduct": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "ProductCopy"
     }
    },
    "terms": {
     "is": "shared",
     "name": "ProductTerms"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeProject": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "ProjectPlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeRole": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeRoom": {
   "is": "fields",
   "of": {
    "capacity": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeSeries": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    },
    "repeats": {
     "is": "shared",
     "name": "Repeats"
    },
    "shift_days": {
     "is": "whole",
     "least": -6,
     "most": 6
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeService": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "ServiceCopy"
     }
    },
    "default_capacity": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "minutes": {
     "is": "whole",
     "least": 5,
     "most": 1440
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeSession": {
   "is": "fields",
   "of": {
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeShortLink": {
   "is": "fields",
   "of": {
    "target": {
     "is": "kind",
     "kind": "web_address_2"
    }
   }
  },
  "ChangeSite": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "origins": {
     "is": "list",
     "of": {
      "is": "line",
      "most": 500
     }
    },
    "returns": {
     "is": "list",
     "of": {
      "is": "kind",
      "kind": "web_address_2"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeStudio": {
   "is": "fields",
   "of": {
    "language": {
     "is": "kind",
     "kind": "language"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "time_zone": {
     "is": "kind",
     "kind": "time_zone"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeTag": {
   "is": "fields",
   "of": {
    "color": {
     "is": "kind",
     "kind": "color"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "ChangeTask": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "TaskPlan"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeVideo": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "VideoCopy"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ChangeVisits": {
   "is": "fields",
   "of": {
    "more": {
     "is": "whole",
     "least": -1000,
     "most": 1000
    }
   }
  },
  "ClaimLiveGift": {
   "is": "fields",
   "of": {
    "news_words": {
     "is": "line",
     "least": 1,
     "most": 1000
    }
   }
  },
  "CloseMonth": {
   "is": "fields",
   "of": {
    "through": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "CodeOff": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "bps": {
       "is": "whole",
       "least": 1,
       "most": 10000
      },
      "type": {
       "is": "word",
       "word": "percent"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "amount": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "amount"
      }
     }
    }
   ]
  },
  "CommentOnTask": {
   "is": "fields",
   "of": {
    "text": {
     "is": "lines",
     "least": 1,
     "most": 2000
    }
   }
  },
  "ConfirmAuthenticator": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "app_code"
    }
   }
  },
  "ConnectOldSystem": {
   "is": "fields",
   "of": {
    "country_code": {
     "is": "line",
     "most": 3
    },
    "site": {
     "is": "line",
     "least": 1,
     "most": 20
    },
    "user": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "ConnectTexts": {
   "is": "fields",
   "of": {
    "account": {
     "is": "kind",
     "kind": "text_account"
    },
    "key": {
     "is": "kind",
     "kind": "text_key"
    },
    "service": {
     "is": "kind",
     "kind": "text_service"
    }
   }
  },
  "ContactAddress": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "email": {
       "is": "kind",
       "kind": "email"
      },
      "type": {
       "is": "word",
       "word": "email"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "phone": {
       "is": "kind",
       "kind": "phone"
      },
      "type": {
       "is": "word",
       "word": "phone"
      }
     }
    }
   ]
  },
  "CountCash": {
   "is": "fields",
   "of": {
    "banked": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "counted": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "expected": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "note": {
     "is": "line",
     "most": 300
    }
   }
  },
  "CreateApiKey": {
   "is": "fields",
   "of": {
    "days": {
     "is": "whole",
     "least": 1,
     "most": 365
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateAppointmentOption": {
   "is": "fields",
   "of": {
    "option": {
     "is": "shared",
     "name": "OptionPlan"
    }
   }
  },
  "CreateCampaign": {
   "is": "fields",
   "of": {
    "audience": {
     "is": "shared",
     "name": "Audience3"
    },
    "letters": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "CampaignLetter"
     }
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateChannel": {
   "is": "fields",
   "of": {
    "link": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateClientLevel": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateCourseRun": {
   "is": "fields",
   "of": {
    "days": {
     "is": "list",
     "of": {
      "is": "kind",
      "kind": "day"
     }
    },
    "join_until": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    },
    "places": {
     "is": "whole",
     "least": 1,
     "most": 4294967295
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    }
   }
  },
  "CreateDiscount": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "DiscountPlan"
    }
   }
  },
  "CreateExperiment": {
   "is": "fields",
   "of": {
    "goal_days": {
     "is": "whole",
     "least": 1,
     "most": 60
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "slot": {
     "is": "kind",
     "kind": "slug"
    },
    "versions": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "VersionDraft"
     }
    }
   }
  },
  "CreateFeed": {
   "is": "fields",
   "of": {
    "hashtag": {
     "is": "kind",
     "kind": "hashtag",
     "maybe": true
    },
    "most": {
     "is": "whole",
     "least": 1,
     "most": 24
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateFlag": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "tags": {
     "is": "list",
     "of": {
      "is": "line",
      "least": 1,
      "most": 40
     }
    },
    "variations": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "Variation"
     }
    }
   }
  },
  "CreateFlagTest": {
   "is": "fields",
   "of": {
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "plan": {
     "is": "shared",
     "name": "FlagTestPlan"
    }
   }
  },
  "CreateFlagTrigger": {
   "is": "fields",
   "of": {
    "key": {
     "is": "kind",
     "kind": "slug"
    }
   }
  },
  "CreateForm": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "FormBody"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "valid_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    }
   }
  },
  "CreateIdea": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 5000
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateLocation": {
   "is": "fields",
   "of": {
    "address": {
     "is": "shared",
     "name": "Address"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateMarketingPlan": {
   "is": "fields",
   "of": {
    "first_day": {
     "is": "kind",
     "kind": "day"
    },
    "goal": {
     "is": "shared",
     "name": "PlanGoal"
    },
    "last_day": {
     "is": "kind",
     "kind": "day"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateMetric": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "measure": {
     "is": "shared",
     "name": "MetricMeasure"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreatePerson": {
   "is": "fields",
   "of": {
    "details": {
     "is": "shared",
     "name": "PersonDetails"
    },
    "email": {
     "is": "kind",
     "kind": "email",
     "maybe": true
    },
    "phone": {
     "is": "kind",
     "kind": "phone",
     "maybe": true
    }
   }
  },
  "CreatePosts": {
   "is": "fields",
   "of": {
    "body": {
     "is": "shared",
     "name": "PostBody"
    }
   }
  },
  "CreateProduct": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "ProductCopy"
     }
    },
    "price": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "terms": {
     "is": "shared",
     "name": "ProductTerms"
    }
   }
  },
  "CreateProject": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "ProjectPlan"
    }
   }
  },
  "CreateRole": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateRoom": {
   "is": "fields",
   "of": {
    "capacity": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateSeries": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    },
    "repeats": {
     "is": "shared",
     "name": "Repeats"
    }
   }
  },
  "CreateService": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "ServiceCopy"
     }
    },
    "default_capacity": {
     "is": "whole",
     "least": 1,
     "most": 10000
    },
    "minutes": {
     "is": "whole",
     "least": 5,
     "most": 1440
    }
   }
  },
  "CreateSession": {
   "is": "fields",
   "of": {
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "plan": {
     "is": "shared",
     "name": "Plan"
    }
   }
  },
  "CreateShortLink": {
   "is": "fields",
   "of": {
    "medium": {
     "is": "kind",
     "kind": "slug"
    },
    "source": {
     "is": "kind",
     "kind": "slug"
    },
    "target": {
     "is": "kind",
     "kind": "web_address_2"
    }
   }
  },
  "CreateSite": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "origins": {
     "is": "list",
     "of": {
      "is": "line",
      "most": 500
     }
    },
    "returns": {
     "is": "list",
     "of": {
      "is": "kind",
      "kind": "web_address_2"
     }
    }
   }
  },
  "CreateSiteKey": {
   "is": "fields",
   "of": {
    "days": {
     "is": "whole",
     "least": 1,
     "most": 400
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateStudio": {
   "is": "fields",
   "of": {
    "language": {
     "is": "kind",
     "kind": "language"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "time_zone": {
     "is": "kind",
     "kind": "time_zone"
    }
   }
  },
  "CreateTag": {
   "is": "fields",
   "of": {
    "color": {
     "is": "kind",
     "kind": "color"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "CreateTask": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "TaskPlan"
    }
   }
  },
  "CustomAmount": {
   "is": "fields",
   "of": {
    "least": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "most": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "CutOver": {
   "is": "fields",
   "of": {
    "autopay_off_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "note": {
     "is": "lines",
     "most": 1000
    }
   }
  },
  "DecideExperiment": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "DecideSubstitute": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Deposit": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "DeskPayment": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "DeskPolicy": {
   "is": "fields",
   "of": {
    "discount_most": {
     "is": "whole",
     "least": 0,
     "most": 10000
    }
   }
  },
  "DiscountPlan": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "discount_code"
    },
    "from": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    },
    "most_each": {
     "is": "whole",
     "least": 1,
     "most": 4294967295
    },
    "most_uses": {
     "is": "whole",
     "least": 1,
     "most": 4294967295
    },
    "off": {
     "is": "shared",
     "name": "CodeOff"
    },
    "until": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    }
   }
  },
  "DropStarted": {
   "is": "fields",
   "of": {
    "about": {
     "is": "line",
     "most": 80
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "EndPayTerms": {
   "is": "fields",
   "of": {
    "until": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "EndSeries": {
   "is": "fields",
   "of": {
    "last_day": {
     "is": "kind",
     "kind": "day"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "EndStandingTime": {
   "is": "fields",
   "of": {
    "last_day": {
     "is": "kind",
     "kind": "day"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "EndTaxRate": {
   "is": "fields",
   "of": {
    "until": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "EraseMe": {
   "is": "fields",
   "of": {
    "typed_name": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "ErasePerson": {
   "is": "fields",
   "of": {
    "typed_name": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "ExplainDifference": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "most": 1000
    },
    "outside_id": {
     "is": "line",
     "most": 500
    }
   }
  },
  "FinishEmailSignIn": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "emailed_code"
    }
   }
  },
  "FinishMyEmail": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "emailed_code"
    }
   }
  },
  "FinishPasskey": {
   "is": "fields",
   "of": {
    "label": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "FinishSecondStep": {
   "is": "fields",
   "of": {
    "proof": {
     "is": "shared",
     "name": "SecondProof"
    }
   }
  },
  "FinishSiteSignIn": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "code": {
       "is": "kind",
       "kind": "emailed_code"
      },
      "type": {
       "is": "word",
       "word": "code"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "grant"
      }
     }
    }
   ]
  },
  "FlagStep": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "turn_on"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "turn_off"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "set_off"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "serve": {
       "is": "shared",
       "name": "Serve"
      },
      "type": {
       "is": "word",
       "word": "set_otherwise"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "place": {
       "is": "whole",
       "least": 0
      },
      "rule": {
       "is": "shared",
       "name": "Rule"
      },
      "type": {
       "is": "word",
       "word": "add_rule"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "rule": {
       "is": "shared",
       "name": "Rule"
      },
      "type": {
       "is": "word",
       "word": "change_rule"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "remove_rule"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "place": {
       "is": "whole",
       "least": 0
      },
      "type": {
       "is": "word",
       "word": "move_rule"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "choose"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "unchoose"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "set_needs"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "draw_again"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "go_back"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "hold"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "go_on"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "setting": {
       "is": "shared",
       "name": "Setting"
      },
      "type": {
       "is": "word",
       "word": "replace"
      }
     }
    }
   ]
  },
  "FlagTestPlan": {
   "is": "fields",
   "of": {
    "days": {
     "is": "whole",
     "least": 1,
     "most": 92
    },
    "hypothesis": {
     "is": "lines",
     "most": 5000
    },
    "judging": {
     "is": "shared",
     "name": "Judging"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "visitors": {
     "is": "whole",
     "least": 20,
     "most": 1000000
    }
   }
  },
  "FormBody": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "FormCopy"
     }
    },
    "questions": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "Question"
     }
    }
   }
  },
  "FormCopy": {
   "is": "fields",
   "of": {
    "text": {
     "is": "lines",
     "most": 20000
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "FreezeMembership": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "until": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "FreezeMyMembership": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "until": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "FreezePolicy": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "never"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "type": {
       "is": "word",
       "word": "days_in_a_year"
      }
     }
    }
   ]
  },
  "GiveBackWeek": {
   "is": "fields",
   "of": {
    "because": {
     "is": "lines",
     "least": 1,
     "most": 500
    },
    "monday": {
     "is": "kind",
     "kind": "day"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "GiveClientLevel": {
   "is": "fields",
   "of": {
    "last_day": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    }
   }
  },
  "GiveRole": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email",
     "maybe": true
    }
   }
  },
  "HoldPay": {
   "is": "fields",
   "of": {
    "because": {
     "is": "lines",
     "least": 1,
     "most": 500
    },
    "day": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "HourLimits": {
   "is": "fields",
   "of": {
    "most_minutes": {
     "is": "whole",
     "least": 1,
     "most": 10080
    },
    "usual_minutes": {
     "is": "whole",
     "least": 1,
     "most": 10080
    }
   }
  },
  "InstructorCopy": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "summary": {
     "is": "line",
     "most": 300
    }
   }
  },
  "InviteToMeeting": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    }
   }
  },
  "Judging": {
   "is": "fields",
   "of": {
    "sure_at_bps": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "KeepStarted": {
   "is": "fields",
   "of": {
    "about": {
     "is": "line",
     "most": 80
    },
    "step": {
     "is": "whole",
     "least": 1,
     "most": 20
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "KindPlan": {
   "is": "fields",
   "of": {
    "minutes": {
     "is": "whole",
     "least": 1,
     "most": 12000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "LanePlan": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "Lasts": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "type": {
       "is": "word",
       "word": "days"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "months"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "forever"
      }
     }
    }
   ]
  },
  "Layout": {
   "is": "fields",
   "of": {
    "columns": {
     "is": "map",
     "of": {
      "is": "whole",
      "least": 0
     }
    },
    "writing": {
     "is": "shared",
     "name": "Writing"
    }
   }
  },
  "ListInSegment": {
   "is": "fields",
   "of": {
    "until": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    }
   }
  },
  "LiveCopy": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 2000
    },
    "handout": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 120
    }
   }
  },
  "LiveGift": {
   "is": "fields",
   "of": {
    "stays_for": {
     "is": "whole",
     "least": 1,
     "most": 240
    }
   }
  },
  "LivePlan": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "LiveCopy"
     }
    },
    "elsewhere": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "gift": {
     "is": "shared",
     "name": "LiveGift"
    },
    "language": {
     "is": "kind",
     "kind": "language"
    },
    "seats": {
     "is": "whole",
     "least": 1,
     "most": 500
    },
    "when": {
     "is": "shared",
     "name": "LiveWhen"
    }
   }
  },
  "LiveWhen": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "now"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "day": {
       "is": "kind",
       "kind": "day"
      },
      "minutes": {
       "is": "whole",
       "least": 5,
       "most": 240
      },
      "time": {
       "is": "kind",
       "kind": "time"
      },
      "type": {
       "is": "word",
       "word": "at"
      }
     }
    }
   ]
  },
  "MarkPayPaid": {
   "is": "fields",
   "of": {
    "paid": {
     "is": "shared",
     "name": "PayPaid"
    }
   }
  },
  "MarkPosted": {
   "is": "fields",
   "of": {
    "link": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "MetricCounting": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "happened"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "how_often"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "percentile": {
       "is": "whole",
       "least": 0,
       "most": 255
      },
      "type": {
       "is": "word",
       "word": "amount"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "steps"
      }
     }
    }
   ]
  },
  "MetricMeasure": {
   "is": "fields",
   "of": {
    "counting": {
     "is": "shared",
     "name": "MetricCounting"
    },
    "hours": {
     "is": "whole",
     "least": 1,
     "most": 2160
    }
   }
  },
  "MoveAppointment": {
   "is": "fields",
   "of": {
    "starts_at": {
     "is": "kind",
     "kind": "moment"
    }
   }
  },
  "MoveAppointmentForClient": {
   "is": "fields",
   "of": {
    "starts_at": {
     "is": "kind",
     "kind": "moment"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "MovePost": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "when": {
     "is": "shared",
     "name": "PostWhen"
    }
   }
  },
  "MoveTask": {
   "is": "fields",
   "of": {
    "comment": {
     "is": "lines",
     "most": 2000
    },
    "days": {
     "is": "shared",
     "name": "TaskDays"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "NoteContent": {
   "is": "fields",
   "of": {
    "text": {
     "is": "lines",
     "least": 1,
     "most": 2000
    }
   }
  },
  "NoteFlagsShown": {
   "is": "fields",
   "of": {
    "shown": {
     "is": "map",
     "of": {
      "is": "map",
      "of": {
       "is": "whole",
       "least": 0,
       "most": 4294967295
      }
     }
    }
   }
  },
  "NoteMoneyReturned": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "line",
     "least": 1,
     "most": 300
    }
   }
  },
  "NotePaperForm": {
   "is": "fields",
   "of": {
    "edition": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "OnDays": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "every"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "day": {
       "is": "kind",
       "kind": "day"
      },
      "type": {
       "is": "word",
       "word": "only"
      }
     }
    }
   ]
  },
  "OpenHours": {
   "is": "fields",
   "of": {
    "from": {
     "is": "kind",
     "kind": "time"
    },
    "on": {
     "is": "shared",
     "name": "OnDays"
    },
    "until": {
     "is": "kind",
     "kind": "time"
    }
   }
  },
  "OpenSavedCards": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "emailed_code"
    }
   }
  },
  "OptionCopy": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "summary": {
     "is": "line",
     "most": 300
    }
   }
  },
  "OptionPlan": {
   "is": "fields",
   "of": {
    "after_minutes": {
     "is": "whole",
     "least": 0,
     "most": 240
    },
    "before_minutes": {
     "is": "whole",
     "least": 0,
     "most": 240
    },
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "OptionCopy"
     }
    },
    "deposit": {
     "is": "shared",
     "name": "Deposit"
    },
    "minutes": {
     "is": "whole",
     "least": 5,
     "most": 1440
    },
    "pay_days": {
     "is": "whole",
     "least": 1,
     "most": 90
    },
    "people_max": {
     "is": "whole",
     "least": 1,
     "most": 50
    },
    "position": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "uses": {
     "is": "whole",
     "least": 1,
     "most": 65535
    }
   }
  },
  "Owner": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    },
    "family_name": {
     "is": "line",
     "most": 80
    },
    "given_name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "PasswordSignIn": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    }
   }
  },
  "PauseExperiment": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "PayInBox": {
   "is": "fields",
   "of": {
    "robot_answer": {
     "is": "text",
     "least": 1,
     "most": 2048
    },
    "with": {
     "is": "shared",
     "name": "PayWith"
    }
   }
  },
  "PayPaid": {
   "is": "fields",
   "of": {
    "on": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "PayPeriod": {
   "is": "fields",
   "of": {
    "first_monday": {
     "is": "kind",
     "kind": "day"
    },
    "weeks": {
     "is": "whole",
     "least": 1,
     "most": 5
    }
   }
  },
  "PaySale": {
   "is": "fields",
   "of": {
    "payments": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "DeskPayment"
     }
    }
   }
  },
  "PayTerms": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "base": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "bonus": {
       "is": "shared",
       "name": "Bonus"
      },
      "type": {
       "is": "word",
       "word": "per_session"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "each": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "least": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "most": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "per_person"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "rate": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "per_taught_hour"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "costs": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "fees": {
       "is": "whole",
       "least": 0,
       "most": 10000
      },
      "least": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "member_visit": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "share": {
       "is": "whole",
       "least": 0,
       "most": 10000
      },
      "type": {
       "is": "word",
       "word": "share"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "rate": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "hourly"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "salary"
      },
      "yearly": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "not_paid_here"
      }
     }
    }
   ]
  },
  "PayToRelease": {
   "is": "fields",
   "of": {
    "to_pay": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "total": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "PayWith": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "confirmation_token": {
       "is": "text",
       "least": 1,
       "most": 255
      },
      "email": {
       "is": "kind",
       "kind": "email",
       "maybe": true
      },
      "type": {
       "is": "word",
       "word": "new_card"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "saved_card"
      }
     }
    }
   ]
  },
  "PersonDetails": {
   "is": "fields",
   "of": {
    "born_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "family_name": {
     "is": "line",
     "most": 80
    },
    "given_name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "language": {
     "is": "kind",
     "kind": "language",
     "maybe": true
    },
    "pronouns": {
     "is": "line",
     "most": 40
    }
   }
  },
  "Plan": {
   "is": "fields",
   "of": {
    "capacity": {
     "is": "whole",
     "least": 0,
     "most": 10000
    },
    "minutes": {
     "is": "whole",
     "least": 5,
     "most": 1440
    },
    "online_capacity": {
     "is": "whole",
     "least": 0,
     "most": 10000
    },
    "time": {
     "is": "kind",
     "kind": "time"
    }
   }
  },
  "PlanFlagChange": {
   "is": "fields",
   "of": {
    "at": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "note": {
     "is": "line",
     "most": 300
    },
    "steps": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "FlagStep"
     }
    }
   }
  },
  "PlanGoal": {
   "is": "fields",
   "of": {
    "target": {
     "is": "whole",
     "least": 1,
     "most": 1000000
    }
   }
  },
  "PlanLive": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "LivePlan"
    }
   }
  },
  "PostBody": {
   "is": "fields",
   "of": {
    "first_comment": {
     "is": "lines",
     "most": 70000
    },
    "text": {
     "is": "lines",
     "most": 70000
    },
    "title": {
     "is": "line",
     "most": 300
    }
   }
  },
  "PostWhen": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "next_free_time"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "at": {
       "is": "kind",
       "kind": "moment"
      },
      "type": {
       "is": "word",
       "word": "at"
      }
     }
    }
   ]
  },
  "PostingTime": {
   "is": "fields",
   "of": {
    "time": {
     "is": "kind",
     "kind": "time"
    }
   }
  },
  "PostponeTask": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "lines",
     "most": 2000
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "ProductCopy": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "summary": {
     "is": "line",
     "most": 300
    }
   }
  },
  "ProductTerms": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "drop_in"
      },
      "valid": {
       "is": "shared",
       "name": "Validity"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "pack"
      },
      "uses": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "valid": {
       "is": "shared",
       "name": "Validity"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "commitment": {
       "is": "whole",
       "least": 1,
       "most": 255
      },
      "every": {
       "is": "shared",
       "name": "BillingInterval"
      },
      "freeze": {
       "is": "shared",
       "name": "FreezePolicy"
      },
      "rollover": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "sign_up_fee": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "membership"
      },
      "uses": {
       "is": "shared",
       "name": "UsesPerPeriod"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "course"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "choices": {
       "is": "list",
       "of": {
        "is": "money",
        "least": -9007199254740991,
        "most": 9007199254740991
       }
      },
      "custom": {
       "is": "shared",
       "name": "CustomAmount"
      },
      "lasts": {
       "is": "shared",
       "name": "Lasts"
      },
      "type": {
       "is": "word",
       "word": "gift_card"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "retail"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "fee"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "minutes": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "type": {
       "is": "word",
       "word": "rental"
      }
     }
    }
   ]
  },
  "ProjectPlan": {
   "is": "fields",
   "of": {
    "due_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "starts_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    }
   }
  },
  "ProposeChanges": {
   "is": "fields",
   "of": {
    "title": {
     "is": "line",
     "least": 1,
     "most": 120
    }
   }
  },
  "PublishForm": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "FormBody"
    },
    "valid_days": {
     "is": "whole",
     "least": 1,
     "most": 3650
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Question": {
   "is": "fields",
   "of": {
    "ask": {
     "is": "map",
     "of": {
      "is": "line",
      "least": 1,
      "most": 500
     }
    },
    "key": {
     "is": "text",
     "least": 1,
     "most": 40
    },
    "kind": {
     "is": "shared",
     "name": "QuestionKind"
    }
   }
  },
  "QuestionKind": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "text"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "yes_no"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "options": {
       "is": "list",
       "of": {
        "is": "map",
        "of": {
         "is": "line",
         "least": 1,
         "most": 200
        }
       }
      },
      "type": {
       "is": "word",
       "word": "one_of"
      }
     }
    }
   ]
  },
  "RefundOrder": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "reason": {
     "is": "line",
     "least": 1,
     "most": 300
    }
   }
  },
  "RegisterDeskComputer": {
   "is": "fields",
   "of": {
    "lock_minutes": {
     "is": "whole",
     "least": 5,
     "most": 60
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "ReleasePay": {
   "is": "fields",
   "of": {
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "people": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "PayToRelease"
     }
    }
   }
  },
  "RemoveFlagSegment": {
   "is": "fields",
   "of": {
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "RenameClientLevel": {
   "is": "fields",
   "of": {
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "Repeats": {
   "is": "fields",
   "of": {
    "every_weeks": {
     "is": "whole",
     "least": 1,
     "most": 8
    },
    "until": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    }
   }
  },
  "RequestAppointment": {
   "is": "fields",
   "of": {
    "message": {
     "is": "lines",
     "most": 1000
    }
   }
  },
  "ResetSecondFactor": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email",
     "maybe": true
    }
   }
  },
  "Rule": {
   "is": "fields",
   "of": {
    "name": {
     "is": "text",
     "most": 80
    },
    "serve": {
     "is": "shared",
     "name": "Serve"
    }
   }
  },
  "RuleSet": {
   "is": "fields",
   "of": {
    "cancel_minutes": {
     "is": "whole",
     "least": 0,
     "most": 20160
    },
    "closes_minutes": {
     "is": "whole",
     "least": 0,
     "most": 10080
    },
    "extra_days": {
     "is": "whole",
     "least": 0,
     "most": 366
    },
    "late_fee": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "no_show_fee": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "offer_minutes": {
     "is": "whole",
     "least": 5,
     "most": 2880
    },
    "opens_days": {
     "is": "whole",
     "least": 1,
     "most": 366
    },
    "quiet_minutes": {
     "is": "whole",
     "least": 0,
     "most": 2880
    },
    "remind_hours": {
     "is": "whole",
     "least": 0,
     "most": 168
    },
    "waitlist_most": {
     "is": "whole",
     "least": 1,
     "most": 500
    }
   }
  },
  "SaleDiscount": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "bps": {
       "is": "whole",
       "least": 1,
       "most": 10000
      },
      "type": {
       "is": "word",
       "word": "percent"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "amount": {
       "is": "money",
       "least": -9007199254740991,
       "most": 9007199254740991
      },
      "type": {
       "is": "word",
       "word": "amount"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "code": {
       "is": "line",
       "most": 40
      },
      "type": {
       "is": "word",
       "word": "code"
      }
     }
    }
   ]
  },
  "SaleLine": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "quantity": {
     "is": "whole",
     "least": 1,
     "most": 50
    }
   }
  },
  "SaveFlagSegment": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "rules": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "SegmentRule"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SaveTimeLine": {
   "is": "fields",
   "of": {
    "plan": {
     "is": "shared",
     "name": "TimeLinePlan"
    }
   }
  },
  "ScheduleCampaign": {
   "is": "fields",
   "of": {
    "send_at": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SecondProof": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "passkey"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "code": {
       "is": "kind",
       "kind": "app_code"
      },
      "type": {
       "is": "word",
       "word": "authenticator"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "code": {
       "is": "kind",
       "kind": "recovery_code"
      },
      "type": {
       "is": "word",
       "word": "recovery_code"
      }
     }
    }
   ]
  },
  "SegmentRule": {
   "is": "fields",
   "of": {
    "share_bps": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "SendPostBack": {
   "is": "fields",
   "of": {
    "note": {
     "is": "lines",
     "least": 1,
     "most": 1000
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SendWeek": {
   "is": "fields",
   "of": {
    "monday": {
     "is": "kind",
     "kind": "day"
    },
    "reason": {
     "is": "lines",
     "most": 500
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Serve": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "one"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "shares": {
       "is": "list",
       "of": {
        "is": "shared",
        "name": "Share"
       }
      },
      "type": {
       "is": "word",
       "word": "split"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "steps": {
       "is": "list",
       "of": {
        "is": "shared",
        "name": "Step"
       }
      },
      "type": {
       "is": "word",
       "word": "gradual"
      }
     }
    }
   ]
  },
  "ServiceCopy": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 5000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "summary": {
     "is": "line",
     "most": 300
    }
   }
  },
  "SetBookableHours": {
   "is": "fields",
   "of": {
    "hours": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "OpenHours"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetBookingRules": {
   "is": "fields",
   "of": {
    "rules": {
     "is": "shared",
     "name": "RuleSet"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetDeskPin": {
   "is": "fields",
   "of": {
    "pin": {
     "is": "kind",
     "kind": "desk_pin"
    }
   }
  },
  "SetDeskRules": {
   "is": "fields",
   "of": {
    "rules": {
     "is": "shared",
     "name": "DeskPolicy"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetFlag": {
   "is": "fields",
   "of": {
    "flag_version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "note": {
     "is": "line",
     "most": 300
    },
    "steps": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "FlagStep"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetFlagState": {
   "is": "fields",
   "of": {
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetFormServices": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetHourLimits": {
   "is": "fields",
   "of": {
    "limits": {
     "is": "shared",
     "name": "HourLimits"
    }
   }
  },
  "SetImportFile": {
   "is": "fields",
   "of": {
    "layout": {
     "is": "shared",
     "name": "Layout"
    }
   }
  },
  "SetInstructor": {
   "is": "fields",
   "of": {
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "InstructorCopy"
     }
    },
    "position": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetLetterLanguage": {
   "is": "fields",
   "of": {
    "language": {
     "is": "kind",
     "kind": "language"
    }
   }
  },
  "SetMyFavorites": {
   "is": "fields",
   "of": {
    "keys": {
     "is": "list",
     "of": {
      "is": "kind",
      "kind": "slug"
     }
    }
   }
  },
  "SetMyReminders": {
   "is": "fields",
   "of": {
    "hours_before": {
     "is": "whole",
     "least": 0,
     "most": 168
    }
   }
  },
  "SetMyTexts": {
   "is": "fields",
   "of": {
    "phone": {
     "is": "kind",
     "kind": "phone",
     "maybe": true
    }
   }
  },
  "SetMyWorkHours": {
   "is": "fields",
   "of": {
    "hours": {
     "is": "shared",
     "name": "WorkHours"
    }
   }
  },
  "SetPassEnd": {
   "is": "fields",
   "of": {
    "until": {
     "is": "kind",
     "kind": "day"
    }
   }
  },
  "SetPassword": {
   "is": "fields",
   "of": {
    "password": {
     "is": "password",
     "least": 10,
     "most": 128
    }
   }
  },
  "SetPayPeriod": {
   "is": "fields",
   "of": {
    "period": {
     "is": "shared",
     "name": "PayPeriod"
    }
   }
  },
  "SetPostingTimes": {
   "is": "fields",
   "of": {
    "posting_times": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "PostingTime"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetPrice": {
   "is": "fields",
   "of": {
    "amount": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "from": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    },
    "label": {
     "is": "line",
     "most": 80
    },
    "until": {
     "is": "kind",
     "kind": "moment",
     "maybe": true
    }
   }
  },
  "SetReferralOffer": {
   "is": "fields",
   "of": {
    "off": {
     "is": "shared",
     "name": "CodeOff"
    },
    "reward": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetSubstituteRules": {
   "is": "fields",
   "of": {
    "rules": {
     "is": "shared",
     "name": "SubstitutePolicy"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetTextLimit": {
   "is": "fields",
   "of": {
    "monthly_parts": {
     "is": "whole",
     "least": 0,
     "most": 50000
    }
   }
  },
  "SetTimeRules": {
   "is": "fields",
   "of": {
    "rules": {
     "is": "shared",
     "name": "TimeRules"
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SetTravelTime": {
   "is": "fields",
   "of": {
    "travel_minutes": {
     "is": "whole",
     "least": 0,
     "most": 240
    }
   }
  },
  "SetUp": {
   "is": "fields",
   "of": {
    "code": {
     "is": "line",
     "least": 1,
     "most": 200
    },
    "company_name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "currency": {
     "is": "kind",
     "kind": "currency"
    },
    "language": {
     "is": "kind",
     "kind": "language"
    },
    "owner": {
     "is": "shared",
     "name": "Owner"
    },
    "studio_name": {
     "is": "line",
     "most": 80
    },
    "time_zone": {
     "is": "kind",
     "kind": "time_zone"
    }
   }
  },
  "SetUpBoard": {
   "is": "fields",
   "of": {
    "kinds": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "KindPlan"
     }
    },
    "lanes": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "LanePlan"
     }
    },
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Setting": {
   "is": "fields",
   "of": {
    "draw": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "otherwise": {
     "is": "shared",
     "name": "Serve"
    },
    "rules": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "Rule"
     }
    }
   }
  },
  "SettleDispute": {
   "is": "fields",
   "of": {
    "reason": {
     "is": "line",
     "least": 1,
     "most": 300
    }
   }
  },
  "Share": {
   "is": "fields",
   "of": {
    "share_bps": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "SignForm": {
   "is": "fields",
   "of": {
    "answers": {
     "is": "shared",
     "name": "Answers2"
    },
    "edition": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "signed_name": {
     "is": "line",
     "most": 80
    }
   }
  },
  "SignUpForWebinar": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    },
    "family_name": {
     "is": "line",
     "most": 80
    },
    "given_name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "language": {
     "is": "kind",
     "kind": "language"
    },
    "news_words": {
     "is": "line",
     "least": 1,
     "most": 1000
    }
   }
  },
  "StartCheckout": {
   "is": "fields",
   "of": {
    "code": {
     "is": "line",
     "most": 40
    },
    "lines": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "SaleLine"
     }
    }
   }
  },
  "StartClip": {
   "is": "fields",
   "of": {
    "bytes": {
     "is": "whole",
     "least": 1,
     "most": 500000000
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "StartEmailSignIn": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    },
    "language": {
     "is": "kind",
     "kind": "language",
     "maybe": true
    }
   }
  },
  "StartExperiment": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "StartFlagTest": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "StartImportFile": {
   "is": "fields",
   "of": {
    "bytes": {
     "is": "whole",
     "least": 1,
     "most": 2000000000
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "StartMyEmail": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    },
    "language": {
     "is": "kind",
     "kind": "language",
     "maybe": true
    }
   }
  },
  "StartSale": {
   "is": "fields",
   "of": {
    "discount": {
     "is": "shared",
     "name": "SaleDiscount"
    },
    "lines": {
     "is": "list",
     "of": {
      "is": "shared",
      "name": "SaleLine"
     }
    },
    "tip": {
     "is": "money",
     "least": -9007199254740991,
     "most": 9007199254740991
    }
   }
  },
  "StartSiteSignIn": {
   "is": "fields",
   "of": {
    "email": {
     "is": "kind",
     "kind": "email"
    },
    "language": {
     "is": "kind",
     "kind": "language",
     "maybe": true
    }
   }
  },
  "StartStandingTime": {
   "is": "fields",
   "of": {
    "every_weeks": {
     "is": "whole",
     "least": 1,
     "most": 8
    },
    "from": {
     "is": "kind",
     "kind": "day"
    },
    "time": {
     "is": "kind",
     "kind": "time"
    },
    "until": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    }
   }
  },
  "StartVideo": {
   "is": "fields",
   "of": {
    "bytes": {
     "is": "whole",
     "least": 0
    },
    "copy": {
     "is": "map",
     "of": {
      "is": "shared",
      "name": "VideoCopy"
     }
    },
    "seconds": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "Step": {
   "is": "fields",
   "of": {
    "minutes": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    },
    "share_bps": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "StopFlagTest": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "SubstitutePolicy": {
   "is": "fields",
   "of": {
    "warn_hours": {
     "is": "whole",
     "least": 1,
     "most": 168
    }
   }
  },
  "TaskDays": {
   "is": "fields",
   "of": {
    "due_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "starts_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    }
   }
  },
  "TaskPlan": {
   "is": "fields",
   "of": {
    "due_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "minutes": {
     "is": "whole",
     "least": 1,
     "most": 12000
    },
    "notes": {
     "is": "lines",
     "most": 5000
    },
    "starts_on": {
     "is": "kind",
     "kind": "day",
     "maybe": true
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 200
    }
   }
  },
  "TestAutoEmail": {
   "is": "fields",
   "of": {
    "language": {
     "is": "kind",
     "kind": "language"
    }
   }
  },
  "TestCampaign": {
   "is": "fields",
   "of": {
    "language": {
     "is": "kind",
     "kind": "language"
    }
   }
  },
  "TimeLinePlan": {
   "is": "fields",
   "of": {
    "day": {
     "is": "kind",
     "kind": "day"
    },
    "minutes": {
     "is": "whole",
     "least": 1,
     "most": 1440
    },
    "note": {
     "is": "lines",
     "most": 500
    }
   }
  },
  "TimeRules": {
   "is": "fields",
   "of": {
    "days_ahead": {
     "is": "whole",
     "least": 1,
     "most": 365
    },
    "gap_minutes": {
     "is": "whole",
     "least": 0,
     "most": 480
    },
    "most_a_day": {
     "is": "whole",
     "least": 0,
     "most": 65535
    },
    "notice_minutes": {
     "is": "whole",
     "least": 0,
     "most": 43200
    },
    "start_every_minutes": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "TrackFlagEvent": {
   "is": "fields",
   "of": {
    "event": {
     "is": "kind",
     "kind": "slug"
    }
   }
  },
  "TurnAutoEmail": {
   "is": "fields",
   "of": {
    "version": {
     "is": "whole",
     "least": 0,
     "most": 4294967295
    }
   }
  },
  "UnlockDesk": {
   "is": "fields",
   "of": {
    "pin": {
     "is": "kind",
     "kind": "desk_pin"
    }
   }
  },
  "UpdateMe": {
   "is": "fields",
   "of": {
    "family_name": {
     "is": "line",
     "most": 80
    },
    "given_name": {
     "is": "line",
     "least": 1,
     "most": 80
    }
   }
  },
  "UseGiftCard": {
   "is": "fields",
   "of": {
    "code": {
     "is": "kind",
     "kind": "gift_code"
    }
   }
  },
  "UsesPerPeriod": {
   "is": "either",
   "of": [
    {
     "is": "fields",
     "of": {
      "type": {
       "is": "word",
       "word": "unlimited"
      }
     }
    },
    {
     "is": "fields",
     "of": {
      "count": {
       "is": "whole",
       "least": 1,
       "most": 65535
      },
      "type": {
       "is": "word",
       "word": "count"
      }
     }
    }
   ]
  },
  "Validity": {
   "is": "fields",
   "of": {
    "lasts": {
     "is": "shared",
     "name": "Lasts"
    }
   }
  },
  "Variation": {
   "is": "fields",
   "of": {
    "key": {
     "is": "kind",
     "kind": "slug"
    },
    "name": {
     "is": "text",
     "most": 80
    }
   }
  },
  "VersionContent": {
   "is": "fields",
   "of": {
    "button": {
     "is": "line",
     "most": 60
    },
    "heading": {
     "is": "line",
     "most": 200
    },
    "link": {
     "is": "kind",
     "kind": "web_address_2",
     "maybe": true
    },
    "text": {
     "is": "lines",
     "most": 2000
    }
   }
  },
  "VersionDraft": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "VersionContent"
    },
    "name": {
     "is": "line",
     "least": 1,
     "most": 80
    },
    "share_bps": {
     "is": "whole",
     "least": 0,
     "most": 65535
    }
   }
  },
  "VideoCopy": {
   "is": "fields",
   "of": {
    "description": {
     "is": "lines",
     "most": 2000
    },
    "title": {
     "is": "line",
     "least": 1,
     "most": 120
    }
   }
  },
  "WorkHours": {
   "is": "fields",
   "of": {
    "days": {
     "is": "list",
     "of": {
      "is": "whole",
      "least": 1,
      "most": 7
     }
    },
    "from": {
     "is": "kind",
     "kind": "time"
    },
    "until": {
     "is": "kind",
     "kind": "time"
    }
   }
  },
  "WriteNote": {
   "is": "fields",
   "of": {
    "content": {
     "is": "shared",
     "name": "NoteContent"
    }
   }
  },
  "Writing": {
   "is": "fields",
   "of": {
    "country_code": {
     "is": "text",
     "most": 3
    }
   }
  }
 },
 "paths": {
  "/api/v1/accounts/block": {
   "is": "shared",
   "name": "BlockSignIn"
  },
  "/api/v1/accounts/reset-second-factor": {
   "is": "shared",
   "name": "ResetSecondFactor"
  },
  "/api/v1/agents/allow": {
   "is": "shared",
   "name": "AllowAgent"
  },
  "/api/v1/agents/keys/create": {
   "is": "shared",
   "name": "CreateApiKey"
  },
  "/api/v1/agents/programs/add": {
   "is": "shared",
   "name": "AddProgram"
  },
  "/api/v1/appointments/book": {
   "is": "shared",
   "name": "BookAppointment"
  },
  "/api/v1/appointments/book-for-client": {
   "is": "shared",
   "name": "BookAppointmentForClient"
  },
  "/api/v1/appointments/hours/set": {
   "is": "shared",
   "name": "SetBookableHours"
  },
  "/api/v1/appointments/move": {
   "is": "shared",
   "name": "MoveAppointment"
  },
  "/api/v1/appointments/move-for-client": {
   "is": "shared",
   "name": "MoveAppointmentForClient"
  },
  "/api/v1/appointments/options/change": {
   "is": "shared",
   "name": "ChangeAppointmentOption"
  },
  "/api/v1/appointments/options/create": {
   "is": "shared",
   "name": "CreateAppointmentOption"
  },
  "/api/v1/appointments/requests/accept": {
   "is": "shared",
   "name": "AcceptOffer"
  },
  "/api/v1/appointments/requests/answer": {
   "is": "shared",
   "name": "AnswerRequest"
  },
  "/api/v1/appointments/requests/create": {
   "is": "shared",
   "name": "RequestAppointment"
  },
  "/api/v1/appointments/rules/set": {
   "is": "shared",
   "name": "SetTimeRules"
  },
  "/api/v1/appointments/standing/end": {
   "is": "shared",
   "name": "EndStandingTime"
  },
  "/api/v1/appointments/standing/start": {
   "is": "shared",
   "name": "StartStandingTime"
  },
  "/api/v1/auth/authenticator/confirm": {
   "is": "shared",
   "name": "ConfirmAuthenticator"
  },
  "/api/v1/auth/desk/computers/change": {
   "is": "shared",
   "name": "ChangeDeskComputer"
  },
  "/api/v1/auth/desk/computers/register": {
   "is": "shared",
   "name": "RegisterDeskComputer"
  },
  "/api/v1/auth/desk/pin/set": {
   "is": "shared",
   "name": "SetDeskPin"
  },
  "/api/v1/auth/desk/unlock": {
   "is": "shared",
   "name": "UnlockDesk"
  },
  "/api/v1/auth/email/finish": {
   "is": "shared",
   "name": "FinishEmailSignIn"
  },
  "/api/v1/auth/email/start": {
   "is": "shared",
   "name": "StartEmailSignIn"
  },
  "/api/v1/auth/emails/finish": {
   "is": "shared",
   "name": "FinishMyEmail"
  },
  "/api/v1/auth/emails/start": {
   "is": "shared",
   "name": "StartMyEmail"
  },
  "/api/v1/auth/passkeys/finish": {
   "is": "shared",
   "name": "FinishPasskey"
  },
  "/api/v1/auth/password/set": {
   "is": "shared",
   "name": "SetPassword"
  },
  "/api/v1/auth/password/sign-in": {
   "is": "shared",
   "name": "PasswordSignIn"
  },
  "/api/v1/auth/second-step/finish": {
   "is": "shared",
   "name": "FinishSecondStep"
  },
  "/api/v1/board/set-up": {
   "is": "shared",
   "name": "SetUpBoard"
  },
  "/api/v1/bookings/change": {
   "is": "shared",
   "name": "ChangeClass"
  },
  "/api/v1/bookings/create": {
   "is": "shared",
   "name": "BookSession"
  },
  "/api/v1/change-sets/propose": {
   "is": "shared",
   "name": "ProposeChanges"
  },
  "/api/v1/checkout/box/pay": {
   "is": "shared",
   "name": "PayInBox"
  },
  "/api/v1/checkout/box/saved-card/open": {
   "is": "shared",
   "name": "OpenSavedCards"
  },
  "/api/v1/checkout/start": {
   "is": "shared",
   "name": "StartCheckout"
  },
  "/api/v1/client-levels/create": {
   "is": "shared",
   "name": "CreateClientLevel"
  },
  "/api/v1/client-levels/give": {
   "is": "shared",
   "name": "GiveClientLevel"
  },
  "/api/v1/client-levels/rename": {
   "is": "shared",
   "name": "RenameClientLevel"
  },
  "/api/v1/company/change": {
   "is": "shared",
   "name": "ChangeCompany"
  },
  "/api/v1/courses/cancel": {
   "is": "shared",
   "name": "CancelCourseRun"
  },
  "/api/v1/courses/change": {
   "is": "shared",
   "name": "ChangeCourseRun"
  },
  "/api/v1/courses/create": {
   "is": "shared",
   "name": "CreateCourseRun"
  },
  "/api/v1/courses/sessions/create": {
   "is": "shared",
   "name": "AddCourseSession"
  },
  "/api/v1/desk/sale/pay": {
   "is": "shared",
   "name": "PaySale"
  },
  "/api/v1/desk/sale/start": {
   "is": "shared",
   "name": "StartSale"
  },
  "/api/v1/discounts/change": {
   "is": "shared",
   "name": "ChangeDiscount"
  },
  "/api/v1/discounts/create": {
   "is": "shared",
   "name": "CreateDiscount"
  },
  "/api/v1/flags/change": {
   "is": "shared",
   "name": "ChangeFlag"
  },
  "/api/v1/flags/create": {
   "is": "shared",
   "name": "CreateFlag"
  },
  "/api/v1/flags/metrics/change": {
   "is": "shared",
   "name": "ChangeMetric"
  },
  "/api/v1/flags/metrics/create": {
   "is": "shared",
   "name": "CreateMetric"
  },
  "/api/v1/flags/plans/create": {
   "is": "shared",
   "name": "PlanFlagChange"
  },
  "/api/v1/flags/segments/name": {
   "is": "shared",
   "name": "ListInSegment"
  },
  "/api/v1/flags/segments/remove": {
   "is": "shared",
   "name": "RemoveFlagSegment"
  },
  "/api/v1/flags/segments/save": {
   "is": "shared",
   "name": "SaveFlagSegment"
  },
  "/api/v1/flags/set": {
   "is": "shared",
   "name": "SetFlag"
  },
  "/api/v1/flags/shown": {
   "is": "shared",
   "name": "NoteFlagsShown"
  },
  "/api/v1/flags/state": {
   "is": "shared",
   "name": "SetFlagState"
  },
  "/api/v1/flags/tests/change": {
   "is": "shared",
   "name": "ChangeFlagTest"
  },
  "/api/v1/flags/tests/create": {
   "is": "shared",
   "name": "CreateFlagTest"
  },
  "/api/v1/flags/tests/start": {
   "is": "shared",
   "name": "StartFlagTest"
  },
  "/api/v1/flags/tests/stop": {
   "is": "shared",
   "name": "StopFlagTest"
  },
  "/api/v1/flags/track": {
   "is": "shared",
   "name": "TrackFlagEvent"
  },
  "/api/v1/flags/triggers/create": {
   "is": "shared",
   "name": "CreateFlagTrigger"
  },
  "/api/v1/forms/change": {
   "is": "shared",
   "name": "ChangeForm"
  },
  "/api/v1/forms/create": {
   "is": "shared",
   "name": "CreateForm"
  },
  "/api/v1/forms/publish": {
   "is": "shared",
   "name": "PublishForm"
  },
  "/api/v1/forms/services/set": {
   "is": "shared",
   "name": "SetFormServices"
  },
  "/api/v1/gift-cards/use": {
   "is": "shared",
   "name": "UseGiftCard"
  },
  "/api/v1/imports/connect": {
   "is": "shared",
   "name": "ConnectOldSystem"
  },
  "/api/v1/imports/cut-over": {
   "is": "shared",
   "name": "CutOver"
  },
  "/api/v1/imports/files/set": {
   "is": "shared",
   "name": "SetImportFile"
  },
  "/api/v1/imports/files/start": {
   "is": "shared",
   "name": "StartImportFile"
  },
  "/api/v1/imports/practice/explain": {
   "is": "shared",
   "name": "ExplainDifference"
  },
  "/api/v1/instructors/set": {
   "is": "shared",
   "name": "SetInstructor"
  },
  "/api/v1/letters/answer": {
   "is": "shared",
   "name": "AnswerLetter"
  },
  "/api/v1/letters/language": {
   "is": "shared",
   "name": "SetLetterLanguage"
  },
  "/api/v1/live/change": {
   "is": "shared",
   "name": "ChangeLive"
  },
  "/api/v1/live/gift": {
   "is": "shared",
   "name": "ClaimLiveGift"
  },
  "/api/v1/live/invite": {
   "is": "shared",
   "name": "InviteToMeeting"
  },
  "/api/v1/live/plan": {
   "is": "shared",
   "name": "PlanLive"
  },
  "/api/v1/locations/change": {
   "is": "shared",
   "name": "ChangeLocation"
  },
  "/api/v1/locations/create": {
   "is": "shared",
   "name": "CreateLocation"
  },
  "/api/v1/marketing/auto-emails/change": {
   "is": "shared",
   "name": "ChangeAutoEmail"
  },
  "/api/v1/marketing/auto-emails/test": {
   "is": "shared",
   "name": "TestAutoEmail"
  },
  "/api/v1/marketing/auto-emails/turn": {
   "is": "shared",
   "name": "TurnAutoEmail"
  },
  "/api/v1/marketing/campaigns/cancel": {
   "is": "shared",
   "name": "CancelCampaign"
  },
  "/api/v1/marketing/campaigns/change": {
   "is": "shared",
   "name": "ChangeCampaign"
  },
  "/api/v1/marketing/campaigns/create": {
   "is": "shared",
   "name": "CreateCampaign"
  },
  "/api/v1/marketing/campaigns/schedule": {
   "is": "shared",
   "name": "ScheduleCampaign"
  },
  "/api/v1/marketing/campaigns/test": {
   "is": "shared",
   "name": "TestCampaign"
  },
  "/api/v1/marketing/channels/change": {
   "is": "shared",
   "name": "ChangeChannel"
  },
  "/api/v1/marketing/channels/create": {
   "is": "shared",
   "name": "CreateChannel"
  },
  "/api/v1/marketing/channels/set-posting-times": {
   "is": "shared",
   "name": "SetPostingTimes"
  },
  "/api/v1/marketing/experiments/cancel": {
   "is": "shared",
   "name": "CancelExperiment"
  },
  "/api/v1/marketing/experiments/change": {
   "is": "shared",
   "name": "ChangeExperiment"
  },
  "/api/v1/marketing/experiments/create": {
   "is": "shared",
   "name": "CreateExperiment"
  },
  "/api/v1/marketing/experiments/decide": {
   "is": "shared",
   "name": "DecideExperiment"
  },
  "/api/v1/marketing/experiments/pause": {
   "is": "shared",
   "name": "PauseExperiment"
  },
  "/api/v1/marketing/experiments/start": {
   "is": "shared",
   "name": "StartExperiment"
  },
  "/api/v1/marketing/feeds/change": {
   "is": "shared",
   "name": "ChangeFeed"
  },
  "/api/v1/marketing/feeds/create": {
   "is": "shared",
   "name": "CreateFeed"
  },
  "/api/v1/marketing/ideas/change": {
   "is": "shared",
   "name": "ChangeIdea"
  },
  "/api/v1/marketing/ideas/create": {
   "is": "shared",
   "name": "CreateIdea"
  },
  "/api/v1/marketing/links/change": {
   "is": "shared",
   "name": "ChangeShortLink"
  },
  "/api/v1/marketing/links/create": {
   "is": "shared",
   "name": "CreateShortLink"
  },
  "/api/v1/marketing/media/change": {
   "is": "shared",
   "name": "ChangeMedia"
  },
  "/api/v1/marketing/media/clips/start": {
   "is": "shared",
   "name": "StartClip"
  },
  "/api/v1/marketing/plans/change": {
   "is": "shared",
   "name": "ChangeMarketingPlan"
  },
  "/api/v1/marketing/plans/create": {
   "is": "shared",
   "name": "CreateMarketingPlan"
  },
  "/api/v1/marketing/posts/approve": {
   "is": "shared",
   "name": "ApprovePost"
  },
  "/api/v1/marketing/posts/ask-approval": {
   "is": "shared",
   "name": "AskApproval"
  },
  "/api/v1/marketing/posts/cancel": {
   "is": "shared",
   "name": "CancelPost"
  },
  "/api/v1/marketing/posts/change": {
   "is": "shared",
   "name": "ChangePost"
  },
  "/api/v1/marketing/posts/create": {
   "is": "shared",
   "name": "CreatePosts"
  },
  "/api/v1/marketing/posts/mark-posted": {
   "is": "shared",
   "name": "MarkPosted"
  },
  "/api/v1/marketing/posts/move": {
   "is": "shared",
   "name": "MovePost"
  },
  "/api/v1/marketing/posts/send-back": {
   "is": "shared",
   "name": "SendPostBack"
  },
  "/api/v1/marketing/referrals/set-offer": {
   "is": "shared",
   "name": "SetReferralOffer"
  },
  "/api/v1/me/erase": {
   "is": "shared",
   "name": "EraseMe"
  },
  "/api/v1/me/favorites/set": {
   "is": "shared",
   "name": "SetMyFavorites"
  },
  "/api/v1/me/forms/sign": {
   "is": "shared",
   "name": "SignForm"
  },
  "/api/v1/me/memberships/freeze": {
   "is": "shared",
   "name": "FreezeMyMembership"
  },
  "/api/v1/me/places/add": {
   "is": "shared",
   "name": "AddMyPlace"
  },
  "/api/v1/me/reminders/set": {
   "is": "shared",
   "name": "SetMyReminders"
  },
  "/api/v1/me/texts/set": {
   "is": "shared",
   "name": "SetMyTexts"
  },
  "/api/v1/me/update": {
   "is": "shared",
   "name": "UpdateMe"
  },
  "/api/v1/me/work-hours/set": {
   "is": "shared",
   "name": "SetMyWorkHours"
  },
  "/api/v1/memberships/freeze": {
   "is": "shared",
   "name": "FreezeMembership"
  },
  "/api/v1/money/cash/count": {
   "is": "shared",
   "name": "CountCash"
  },
  "/api/v1/money/close-month": {
   "is": "shared",
   "name": "CloseMonth"
  },
  "/api/v1/money/credit": {
   "is": "shared",
   "name": "ChangeCredit"
  },
  "/api/v1/money/dispute/settle": {
   "is": "shared",
   "name": "SettleDispute"
  },
  "/api/v1/money/expenses/add": {
   "is": "shared",
   "name": "AddExpense"
  },
  "/api/v1/money/refund": {
   "is": "shared",
   "name": "RefundOrder"
  },
  "/api/v1/money/unused/returned": {
   "is": "shared",
   "name": "NoteMoneyReturned"
  },
  "/api/v1/passes/end-day": {
   "is": "shared",
   "name": "SetPassEnd"
  },
  "/api/v1/passes/visits": {
   "is": "shared",
   "name": "ChangeVisits"
  },
  "/api/v1/pay/extras/add": {
   "is": "shared",
   "name": "AddPayExtra"
  },
  "/api/v1/pay/hold": {
   "is": "shared",
   "name": "HoldPay"
  },
  "/api/v1/pay/mark-paid": {
   "is": "shared",
   "name": "MarkPayPaid"
  },
  "/api/v1/pay/release": {
   "is": "shared",
   "name": "ReleasePay"
  },
  "/api/v1/pay/terms/agree": {
   "is": "shared",
   "name": "AgreePay"
  },
  "/api/v1/pay/terms/end": {
   "is": "shared",
   "name": "EndPayTerms"
  },
  "/api/v1/people/change": {
   "is": "shared",
   "name": "ChangePerson"
  },
  "/api/v1/people/contacts/add": {
   "is": "shared",
   "name": "AddContact"
  },
  "/api/v1/people/create": {
   "is": "shared",
   "name": "CreatePerson"
  },
  "/api/v1/people/erase": {
   "is": "shared",
   "name": "ErasePerson"
  },
  "/api/v1/people/forms/on-paper": {
   "is": "shared",
   "name": "NotePaperForm"
  },
  "/api/v1/people/notes/change": {
   "is": "shared",
   "name": "ChangeNote"
  },
  "/api/v1/people/notes/write": {
   "is": "shared",
   "name": "WriteNote"
  },
  "/api/v1/people/places/add": {
   "is": "shared",
   "name": "AddClientPlace"
  },
  "/api/v1/people/places/travel": {
   "is": "shared",
   "name": "SetTravelTime"
  },
  "/api/v1/prices/set": {
   "is": "shared",
   "name": "SetPrice"
  },
  "/api/v1/products/change": {
   "is": "shared",
   "name": "ChangeProduct"
  },
  "/api/v1/products/create": {
   "is": "shared",
   "name": "CreateProduct"
  },
  "/api/v1/projects/change": {
   "is": "shared",
   "name": "ChangeProject"
  },
  "/api/v1/projects/create": {
   "is": "shared",
   "name": "CreateProject"
  },
  "/api/v1/roles/change": {
   "is": "shared",
   "name": "ChangeRole"
  },
  "/api/v1/roles/create": {
   "is": "shared",
   "name": "CreateRole"
  },
  "/api/v1/rooms/change": {
   "is": "shared",
   "name": "ChangeRoom"
  },
  "/api/v1/rooms/create": {
   "is": "shared",
   "name": "CreateRoom"
  },
  "/api/v1/series/change": {
   "is": "shared",
   "name": "ChangeSeries"
  },
  "/api/v1/series/create": {
   "is": "shared",
   "name": "CreateSeries"
  },
  "/api/v1/series/end": {
   "is": "shared",
   "name": "EndSeries"
  },
  "/api/v1/services/change": {
   "is": "shared",
   "name": "ChangeService"
  },
  "/api/v1/services/create": {
   "is": "shared",
   "name": "CreateService"
  },
  "/api/v1/sessions/cancel": {
   "is": "shared",
   "name": "CancelSession"
  },
  "/api/v1/sessions/change": {
   "is": "shared",
   "name": "ChangeSession"
  },
  "/api/v1/sessions/create": {
   "is": "shared",
   "name": "CreateSession"
  },
  "/api/v1/set-up": {
   "is": "shared",
   "name": "SetUp"
  },
  "/api/v1/sites/change": {
   "is": "shared",
   "name": "ChangeSite"
  },
  "/api/v1/sites/create": {
   "is": "shared",
   "name": "CreateSite"
  },
  "/api/v1/sites/keys/create": {
   "is": "shared",
   "name": "CreateSiteKey"
  },
  "/api/v1/sites/session/finish": {
   "is": "shared",
   "name": "FinishSiteSignIn"
  },
  "/api/v1/sites/session/start": {
   "is": "shared",
   "name": "StartSiteSignIn"
  },
  "/api/v1/started/drop": {
   "is": "shared",
   "name": "DropStarted"
  },
  "/api/v1/started/keep": {
   "is": "shared",
   "name": "KeepStarted"
  },
  "/api/v1/studios/booking-rules/set": {
   "is": "shared",
   "name": "SetBookingRules"
  },
  "/api/v1/studios/change": {
   "is": "shared",
   "name": "ChangeStudio"
  },
  "/api/v1/studios/create": {
   "is": "shared",
   "name": "CreateStudio"
  },
  "/api/v1/studios/desk-rules/set": {
   "is": "shared",
   "name": "SetDeskRules"
  },
  "/api/v1/studios/substitute-rules/set": {
   "is": "shared",
   "name": "SetSubstituteRules"
  },
  "/api/v1/substitutes/answer": {
   "is": "shared",
   "name": "AnswerSubstitute"
  },
  "/api/v1/substitutes/ask": {
   "is": "shared",
   "name": "AskForSubstitute"
  },
  "/api/v1/substitutes/decide": {
   "is": "shared",
   "name": "DecideSubstitute"
  },
  "/api/v1/tags/change": {
   "is": "shared",
   "name": "ChangeTag"
  },
  "/api/v1/tags/create": {
   "is": "shared",
   "name": "CreateTag"
  },
  "/api/v1/tasks/change": {
   "is": "shared",
   "name": "ChangeTask"
  },
  "/api/v1/tasks/comment": {
   "is": "shared",
   "name": "CommentOnTask"
  },
  "/api/v1/tasks/create": {
   "is": "shared",
   "name": "CreateTask"
  },
  "/api/v1/tasks/move": {
   "is": "shared",
   "name": "MoveTask"
  },
  "/api/v1/tasks/postpone": {
   "is": "shared",
   "name": "PostponeTask"
  },
  "/api/v1/tax-rates/add": {
   "is": "shared",
   "name": "AddTaxRate"
  },
  "/api/v1/tax-rates/end": {
   "is": "shared",
   "name": "EndTaxRate"
  },
  "/api/v1/team/give-role": {
   "is": "shared",
   "name": "GiveRole"
  },
  "/api/v1/text-accounts/connect": {
   "is": "shared",
   "name": "ConnectTexts"
  },
  "/api/v1/text-accounts/limit": {
   "is": "shared",
   "name": "SetTextLimit"
  },
  "/api/v1/time-cards/approve": {
   "is": "shared",
   "name": "ApproveWeek"
  },
  "/api/v1/time-cards/give-back": {
   "is": "shared",
   "name": "GiveBackWeek"
  },
  "/api/v1/time-cards/limits": {
   "is": "shared",
   "name": "SetHourLimits"
  },
  "/api/v1/time-cards/lines/save": {
   "is": "shared",
   "name": "SaveTimeLine"
  },
  "/api/v1/time-cards/pay-period": {
   "is": "shared",
   "name": "SetPayPeriod"
  },
  "/api/v1/time-cards/send": {
   "is": "shared",
   "name": "SendWeek"
  },
  "/api/v1/videos/change": {
   "is": "shared",
   "name": "ChangeVideo"
  },
  "/api/v1/videos/start": {
   "is": "shared",
   "name": "StartVideo"
  },
  "/api/v1/webhooks/add": {
   "is": "shared",
   "name": "AddWebhook"
  },
  "/api/v1/webinars/sign-up": {
   "is": "shared",
   "name": "SignUpForWebinar"
  }
 }
} };
