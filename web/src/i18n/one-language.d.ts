// The same file with the texts of one language alone. web/one-language.ts leaves out the other.
declare module '*/client.ts?only=en' {
  export const client: typeof import('./client.ts').client;
}
declare module '*/client.ts?only=es' {
  export const client: typeof import('./client.ts').client;
}
declare module '*/staff.ts?only=en' {
  export const staff: typeof import('./staff.ts').staff;
}
declare module '*/staff.ts?only=es' {
  export const staff: typeof import('./staff.ts').staff;
}
declare module '*/room.ts?only=en' {
  export const room: typeof import('./room.ts').room;
}
declare module '*/room.ts?only=es' {
  export const room: typeof import('./room.ts').room;
}
