// One choice of a few, on a page of its own.
import { chosenLanguage, languages, nameOfLanguage, t } from "../language";
import { chosenTheme, nameOfTheme, themes } from "../theme";
import { Form, Page } from "../ui/Page";
import { ChoiceRow, Section } from "../ui/Row";

export function LanguagePage() {
  return (
    <Page title={t("settings.language")}>
      <Form>
        <Section footer={t("settings.language_text")}>
          <Each of={languages}>
            {(choice) => (
              <ChoiceRow label={nameOfLanguage(choice())} selected={chosenLanguage() === choice()} onPress={() => chosenLanguage.set(choice())} />
            )}
          </Each>
        </Section>
      </Form>
    </Page>
  );
}

export function ThemePage() {
  return (
    <Page title={t("settings.theme")}>
      <Form>
        <Section>
          <Each of={themes}>
            {(choice) => (
              <ChoiceRow label={nameOfTheme(choice())} selected={chosenTheme() === choice()} onPress={() => chosenTheme.set(choice())} />
            )}
          </Each>
        </Section>
      </Form>
    </Page>
  );
}
