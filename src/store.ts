// The app's state: the vault lives in Rust, this mirrors what the screens show of it.
import { effect, lifecycle, signal } from "nsh";
import { type AccountCode, type Biometrics, type Outcome, Vault, type VaultState } from "vault-native";
import { t } from "./language";
import { toAccounts } from "./nav";

const vault = new Vault();

const state = signal<VaultState>(vault.state);
const codes = signal<AccountCode[]>([]);
const biometrics = signal<Biometrics>({ support: "unsupported", enabled: false });
const autoLock = signal(60);
const moves = signal(vault.portable);

/** Whether there is a vault, and whether it is open. */
export const vaultState = () => state();
/** The accounts with their codes now, renewed every second. */
export const accounts = () => codes();
export const accountById = (id: string) => codes().find((account) => account.id === id);
/** Unlocking with a fingerprint or face: possible, and on. */
export const biometry = () => biometrics();
/** Whether the accounts move to a new phone with the system's backup. */
export const portable = () => moves();
/** Seconds in the background before the app locks. */
export const autoLockSeconds = () => autoLock();

/** Shows what the vault says now, after anything that changed it. */
function mirror() {
  const next = vault.state;
  if (next !== "unlocked") toAccounts();
  codes.set(vault.codes());
  autoLock.set(vault.autoLock);
  moves.set(vault.portable);
  state.set(next);
}

async function after(outcome: Promise<Outcome> | Outcome): Promise<Outcome> {
  const result = await outcome;
  mirror();
  return result;
}

export async function refreshBiometrics() {
  biometrics.set(await vault.biometrics());
}

/** Whether a new password follows the rules. */
export const checkNewPassword = (password: string): Outcome => vault.checkNewPassword(password);
export const createVault = (password: string) => after(vault.create(password));
export const unlock = (password: string) => after(vault.unlock(password));
export const changePassword = (current: string, next: string) => after(vault.changePassword(current, next));
export const addScanned = (text: string) => after(vault.addScanned(text));
export const addTyped = (issuer: string, name: string, secret: string) => after(vault.addTyped(issuer, name, secret));
export const rename = (id: string, issuer: string, name: string) => after(vault.rename(id, issuer, name));
export const remove = (id: string) => after(vault.remove(id));
export const makePortable = (password: string) => after(vault.makePortable(password));
export const keepHere = () => after(vault.keepHere());
export const setAutoLock = (seconds: number) => after(vault.changeAutoLock(seconds));

export async function unlockWithBiometrics(): Promise<Outcome> {
  const outcome = await after(vault.unlockWithBiometrics(t("unlock.prompt"), t("common.use_password")));
  await refreshBiometrics();
  return outcome;
}

export async function setBiometrics(enabled: boolean): Promise<Outcome> {
  const outcome = await after(vault.setBiometrics(enabled, t("unlock.prompt_enable"), t("common.use_password")));
  await refreshBiometrics();
  return outcome;
}

/** Deletes everything on this phone. */
export async function erase(): Promise<Outcome> {
  const outcome = await after(vault.erase());
  await refreshBiometrics();
  return outcome;
}

export function lock() {
  vault.lock();
  mirror();
}

// The codes move once a second, on the clock's own seconds, while someone can see them.
effect(() => {
  if (state() !== "unlocked" || lifecycle() === "background") return;
  let timer: ReturnType<typeof setTimeout>;
  const tick = () => {
    codes.set(vault.codes());
    timer = setTimeout(tick, 1000 - (Date.now() % 1000));
  };
  timer = setTimeout(tick, 0);
  return () => clearTimeout(timer);
});

// Left in the background, the app locks: by the timer while it runs, and on the way back when the
// system had stopped it.
let leftAt: number | undefined;
effect(() => {
  if (lifecycle() !== "background") {
    if (leftAt === undefined) return;
    const away = Date.now() - leftAt;
    leftAt = undefined;
    // A clock set back tells nothing: lock.
    if (away < 0 || away >= vault.autoLock * 1000) lock();
    return;
  }
  leftAt = Date.now();
  const timer = setTimeout(lock, vault.autoLock * 1000);
  return () => clearTimeout(timer);
});

void refreshBiometrics();
