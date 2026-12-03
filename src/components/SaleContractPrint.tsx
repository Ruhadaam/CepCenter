import { useEffect } from "react";
import { formatDate, toTurkishTitleCase } from "@/lib/format";
import { usePhoneStore } from "@/store/usePhoneStore";

function ContractValue({
  value,
  placeholderDots = "........................",
}: {
  value?: string | null;
  placeholderDots?: string;
}) {
  const clean = value?.trim();
  if (!clean) {
    return <span className="tracking-wider">{placeholderDots}</span>;
  }
  return (
    <span className="border-b border-black/70 px-1 font-semibold">
      {clean}
    </span>
  );
}

function PartyFieldRow({
  label,
  value,
}: {
  label: string;
  value?: string | null;
}) {
  const clean = value?.trim();
  return (
    <div className="flex items-baseline gap-2 text-[14px] leading-relaxed">
      <span className="w-[122px] shrink-0 font-normal">{label}</span>
      <span className="min-w-[160px] flex-1 border-b border-dotted border-black/60 pb-0.5 font-medium">
        {clean || "\u00A0"}
      </span>
    </div>
  );
}

export function SaleContractPrint() {
  const phone = usePhoneStore((s) => s.printingPhone);
  const sellerProfile = usePhoneStore((s) => s.sellerProfile);
  const clearPrintingPhone = usePhoneStore((s) => s.clearPrintingPhone);

  useEffect(() => {
    const handleAfterPrint = () => {
      clearPrintingPhone();
    };
    window.addEventListener("afterprint", handleAfterPrint);
    return () => window.removeEventListener("afterprint", handleAfterPrint);
  }, [clearPrintingPhone]);

  if (!phone) return null;

  const formattedDate = phone.soldAt ? formatDate(phone.soldAt) : "";
  const formattedColor = toTurkishTitleCase(phone.color);
  const deviceLabel = `${phone.brand} ${phone.model} (${phone.storageGb}, ${formattedColor})`;

  const buyerFirstName = toTurkishTitleCase(phone.soldToFirstName);
  const buyerLastName = toTurkishTitleCase(phone.soldToLastName);
  const sellerFirstName = toTurkishTitleCase(sellerProfile.firstName);
  const sellerLastName = toTurkishTitleCase(sellerProfile.lastName);

  return (
    <div
      id="sale-contract-print"
      className="hidden print:block bg-white text-black"
      style={{ fontFamily: 'Georgia, "Times New Roman", serif' }}
    >
      <div className="mx-auto max-w-[170mm] pt-4">
        <h1 className="text-center text-[18px] font-bold tracking-wide uppercase">
          İKİNCİ EL CEP TELEFONU SATIŞ SÖZLEŞMESİ
        </h1>

        <p className="mt-10 text-[15px] leading-[2.1] tracking-normal">
          <ContractValue
            value={formattedDate}
            placeholderDots="...................."
          />{" "}
          tarihinde{" "}
          <ContractValue
            value={phone.imei}
            placeholderDots=".................................."
          />{" "}
          IMEI numaralı{" "}
          <ContractValue
            value={deviceLabel}
            placeholderDots="............................"
          />{" "}
          marka/model cep telefonumu aşağıda alıcı kısmında bilgileri yazan
          kişiye sattım.
        </p>

        <div className="mt-28 grid grid-cols-2 gap-16">
          <div className="space-y-4">
            <h2 className="mb-5 text-[16px] font-semibold tracking-wide">
              ALICI
            </h2>
            <PartyFieldRow label="ADI:" value={buyerFirstName} />
            <PartyFieldRow label="SOYADI:" value={buyerLastName} />
            <PartyFieldRow label="TC KİMLİK NO:" value={phone.soldToTc} />
            <PartyFieldRow label="İMZA:" />
          </div>

          <div className="space-y-4">
            <h2 className="mb-5 text-[16px] font-semibold tracking-wide">
              SATICI
            </h2>
            <PartyFieldRow label="ADI:" value={sellerFirstName} />
            <PartyFieldRow label="SOYADI:" value={sellerLastName} />
            <PartyFieldRow label="TC KİMLİK NO:" value={sellerProfile.tc} />
            <PartyFieldRow label="İMZA:" />
          </div>
        </div>
      </div>
    </div>
  );
}
