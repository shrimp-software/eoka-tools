import { EokaError } from "@cbxss/eoka";

export function classify(error: EokaError): boolean {
  return error.code === "dialog-open";
}
