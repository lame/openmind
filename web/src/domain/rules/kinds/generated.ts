// Made by `npm run gen`. Do not edit.
import type { Rules } from '../rules.ts';

export const kinds = {
 "app_code": {
  "pattern": "^\\p{White_Space}*([0-9]\\p{White_Space}*){6}$",
  "most": 20
 },
 "color": {
  "pattern": "^#[0-9A-Fa-f]{6}$",
  "most": 7
 },
 "country": {
  "pattern": "^[A-Z]{2}$",
  "most": 2
 },
 "currency": {
  "pattern": "^[A-Z]{3}$",
  "most": 3
 },
 "day": {
  "pattern": "^[0-9]{4}-(0[1-9]|1[0-2])-(0[1-9]|[12][0-9]|3[01])$",
  "most": 10
 },
 "desk_pin": {
  "pattern": "^[0-9]{6}$",
  "most": 6
 },
 "discount_code": {
  "pattern": "^(?=.*[A-Za-z])[A-Za-z0-9\\-]{3,20}$",
  "most": 20
 },
 "email": {
  "pattern": "^[^\\s\\x00-\\x1f\\x7f-\\x9f@<>,;\"]+@[^\\s\\x00-\\x1f\\x7f-\\x9f@<>,;\".]+(\\.[^\\s\\x00-\\x1f\\x7f-\\x9f@<>,;\".]+)+$",
  "most": 254
 },
 "emailed_code": {
  "pattern": "^[\\p{White_Space}\\-]*([0-9][\\p{White_Space}\\-]*){8}$",
  "most": 20
 },
 "gift_code": {
  "pattern": "^[ \\-]*([0-9A-Za-z][ \\-]*){16}$",
  "most": 60
 },
 "hashtag": {
  "pattern": "^#?[\\p{Alphabetic}\\p{N}_]{1,100}$",
  "most": 101
 },
 "language": {
  "pattern": "^[a-z]{2,3}(-[A-Z]{2})?$",
  "most": 6
 },
 "moment": {
  "pattern": "^[0-9]{4}-[0-9]{2}-[0-9]{2}[Tt ][0-9]{2}(:?[0-9]{2}){0,2}([.,][0-9]+)?([Zz]|[+\\-][0-9:]+)$",
  "most": 40
 },
 "phone": {
  "pattern": "^\\+[ .()\\-]*[1-9](?:[ .()\\-]*[0-9]){7,14}[ .()\\-]*$",
  "most": 60
 },
 "recovery_code": {
  "pattern": "^[^0-9A-Za-z]*([0-9A-Za-z][^0-9A-Za-z]*){16}$",
  "most": 60
 },
 "slug": {
  "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$",
  "most": 60
 },
 "text_account": {
  "pattern": "^AC[0-9A-Fa-f]{32}$",
  "most": 34
 },
 "text_key": {
  "pattern": "^SK[0-9A-Fa-f]{32}$",
  "most": 34
 },
 "text_service": {
  "pattern": "^MG[0-9A-Fa-f]{32}$",
  "most": 34
 },
 "time": {
  "pattern": "^([01][0-9]|2[0-3]):[0-5][0-9](:[0-5][0-9])?$",
  "most": 8
 },
 "time_zone": {
  "pattern": "^[A-Za-z0-9_+\\-]+(/[A-Za-z0-9_+\\-]+)*$",
  "most": 60
 },
 "web_address": {
  "pattern": "^https://[^\\s/?#\\\\@]+(/[^\\s?#\\\\@]*)?$",
  "most": 500
 },
 "web_address_2": {
  "pattern": "^https://(?=[^/?#]*\\.)[\\p{Alphabetic}\\p{N}\\-.:]+([/?#][^\\s\\x00-\\x1f\\x7f-\\x9f]*)?$",
  "most": 500
 }
} as const satisfies Rules['kinds'];
