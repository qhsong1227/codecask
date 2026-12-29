import { t } from "../language";
import { Button } from "../ui/Button";
import { Gate } from "../ui/Gate";
import { confirmErase } from "./Unlock";

/** The file cannot be read as a vault: nothing but starting over helps. */
export function Damaged() {
  return (
    <Gate icon="alert" title={t("damaged.title")} text={t("damaged.text")}>
      <Button label={t("common.erase_all")} variant="danger" onPress={confirmErase} />
    </Gate>
  );
}
