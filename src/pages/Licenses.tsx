// The licences of the open-source parts, which ask to be passed on with the app.
import { Text, View } from "nsh";
import { t } from "../language";
import licenses from "../licenses.json";
import { Form, Page } from "../ui/Page";

export function Licenses() {
  return (
    <Page title={t("common.licenses")}>
      <Form>
        <Each of={licenses}>
          {(license) => (
            <View class="gap-2">
              <Text role="header" class="text-base font-semibold text-foreground">
                {license().name}
              </Text>
              <Text class="text-sm text-muted-foreground">{license().text}</Text>
            </View>
          )}
        </Each>
      </Form>
    </Page>
  );
}
