import { Loader2, Trash2 } from "lucide-react";
import { Button } from "@/components/ui/button";
import {
  Dialog,
  DialogContent,
  DialogDescription,
  DialogFooter,
  DialogHeader,
  DialogTitle,
} from "@/components/ui/dialog";
import { usePhoneStore } from "@/store/usePhoneStore";

export function DeleteConfirmDialog() {
  const deletingPhone = usePhoneStore((s) => s.deletingPhone);
  const isSubmitting = usePhoneStore((s) => s.isSubmitting);
  const closeDeleteDialog = usePhoneStore((s) => s.closeDeleteDialog);
  const deletePhone = usePhoneStore((s) => s.deletePhone);

  const handleDelete = async () => {
    if (!deletingPhone) return;
    await deletePhone(deletingPhone.id);
  };

  return (
    <Dialog
      open={Boolean(deletingPhone)}
      onOpenChange={(open) => {
        if (!open && !isSubmitting) closeDeleteDialog();
      }}
    >
      <DialogContent className="sm:max-w-md">
        <DialogHeader>
          <DialogTitle className="flex items-center gap-2 text-destructive">
            <Trash2 className="size-4" />
            Kaydı Sil
          </DialogTitle>
          <DialogDescription>
            <strong>
              {deletingPhone?.brand} {deletingPhone?.model}
            </strong>{" "}
            kalıcı olarak silinsin mi?
          </DialogDescription>
        </DialogHeader>
        <DialogFooter>
          <Button
            type="button"
            variant="outline"
            onClick={closeDeleteDialog}
            disabled={isSubmitting}
          >
            Vazgeç
          </Button>
          <Button
            type="button"
            variant="destructive"
            onClick={handleDelete}
            disabled={isSubmitting}
          >
            {isSubmitting && <Loader2 className="size-4 animate-spin" />}
            Sil
          </Button>
        </DialogFooter>
      </DialogContent>
    </Dialog>
  );
}
