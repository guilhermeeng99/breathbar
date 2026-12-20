import { invoke } from "@tauri-apps/api/core";

/** Mirror of Rust's `login_item::LoginState` (SPEC-0016 §3.2). macOS owns it. */
export type LoginState = "on" | "off" | "needsApproval" | "unavailable";
/** What a rejected `set_login_item` carries. */
export type LoginItemError = "signature" | "failed" | "unavailable";

export const LOGIN_STATES: readonly LoginState[] = ["on", "off", "needsApproval", "unavailable"];

export function isLoginState(v: unknown): v is LoginState {
  return (LOGIN_STATES as readonly unknown[]).includes(v);
}

/** An invalid reply is logged and read as `unavailable` (the switch disables). */
function checked(command: string, v: unknown): LoginState {
  if (isLoginState(v)) return v;
  console.error(`${command} returned an unexpected value`, v);
  return "unavailable";
}

export async function getLoginItem(): Promise<LoginState> {
  return checked("get_login_item", await invoke<unknown>("get_login_item"));
}

/** Rejects with a `LoginItemError` string. */
export async function setLoginItem(enabled: boolean): Promise<LoginState> {
  return checked("set_login_item", await invoke<unknown>("set_login_item", { enabled }));
}

/** System Settings › Login Items (the approval note's button). */
export async function openLoginItemsSettings(): Promise<void> {
  await invoke("open_login_items_settings");
}
