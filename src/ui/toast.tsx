import { Overlay, safeArea, signal, Text } from "nsh";
import { Toast, type ToastEntry, ToastManager, ToastStack } from "nsh/base";

const manager = new ToastManager();
const shown = signal<ToastEntry[]>([]);
let timer: ReturnType<typeof setInterval> | undefined;

function sync() {
  shown.set(manager.visible(1));
}

/** Shows a short message over the page for two seconds. */
export function toast(title: string) {
  manager.push(crypto.randomUUID(), { title }, { timeout: 2000 });
  sync();
  timer ??= setInterval(() => {
    if (manager.advance(false).changed) sync();
    if (shown().length === 0) {
      clearInterval(timer);
      timer = undefined;
    }
  }, 50);
}

/** Where the messages show, clear of a button at the bottom of a page and
 * never in the way of a touch; the app has one. */
export function Toaster() {
  return (
    <Overlay class="pointer-events-none inset-x-0 items-center px-5" style={{ bottom: safeArea().bottom + 96 }}>
      <ToastStack placement="bottomCenter" class="w-80">
        <Each of={shown()} key={(entry: ToastEntry) => entry.id}>
          {(entry) => {
            const title = () => (entry().value as { title: string }).title;
            return (
              <Toast
                transitionStatus={entry().status}
                accessibilityLabel={title()}
                swipeDirection="down"
                onDismissRequest={() => {
                  manager.dismiss(entry().id);
                  sync();
                }}
                class="pointer-events-none items-center rounded-full bg-foreground px-5 py-3 transition-all duration-200"
                startingClass="opacity-0 translate-y-4"
                endingClass="opacity-0"
              >
                <Text class="text-base font-medium text-background">{title()}</Text>
              </Toast>
            );
          }}
        </Each>
      </ToastStack>
    </Overlay>
  );
}
