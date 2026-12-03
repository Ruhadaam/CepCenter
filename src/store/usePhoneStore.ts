import { create } from "zustand";
import { toast } from "sonner";
import { formatAppErrorForToast } from "@/lib/errors";
import { getCurrentMonth } from "@/lib/format";
import { logError, logInfo } from "@/lib/logger";
import * as api from "@/lib/tauri";
import type {
  CreatePhoneInput,
  MonthlyHistoryRow,
  MonthlySummary,
  Phone,
  SellPhoneInput,
  SystemStatus,
  UpdatePhoneInput,
} from "@/types/phone";

export type ActiveTab = "stock" | "sold" | "report";
export type SoldScope = "month" | "all";

export interface SellerProfile {
  firstName: string;
  lastName: string;
  tc: string;
}

const SELLER_PROFILE_KEY = "cepcenter_seller_profile";

function loadSellerProfile(): SellerProfile {
  try {
    const raw = localStorage.getItem(SELLER_PROFILE_KEY);
    if (!raw) return { firstName: "", lastName: "", tc: "" };
    const parsed = JSON.parse(raw) as Partial<SellerProfile>;
    return {
      firstName: typeof parsed.firstName === "string" ? parsed.firstName : "",
      lastName: typeof parsed.lastName === "string" ? parsed.lastName : "",
      tc: typeof parsed.tc === "string" ? parsed.tc : "",
    };
  } catch {
    return { firstName: "", lastName: "", tc: "" };
  }
}

function persistSellerProfile(profile: SellerProfile) {
  try {
    localStorage.setItem(SELLER_PROFILE_KEY, JSON.stringify(profile));
  } catch {
    // ignore storage errors
  }
}

function createEmptySummary(month: string): MonthlySummary {
  return {
    month,
    purchasedCount: 0,
    purchasedTotal: 0,
    soldCount: 0,
    soldRevenue: 0,
    soldCost: 0,
    monthlyProfit: 0,
    remainingStockCount: 0,
    remainingStockCost: 0,
  };
}

function notifyError(context: string, err: unknown): string {
  const formatted = formatAppErrorForToast(err);
  void logError(`${context}: ${formatted.logLine}`);
  toast.error(
    formatted.title,
    formatted.description ? { description: formatted.description } : undefined,
  );
  return formatted.description ?? formatted.title;
}

interface PhoneStoreState {
  phones: Phone[];
  summary: MonthlySummary;
  history: MonthlyHistoryRow[];
  systemStatus: SystemStatus | null;
  selectedMonth: string;
  isLoading: boolean;
  isSubmitting: boolean;
  error: string | null;

  stockSearch: string;
  brandFilter: string;
  storageFilter: string;
  soldSearch: string;
  soldScope: SoldScope;
  activeTab: ActiveTab;

  detailPhone: Phone | null;
  printingPhone: Phone | null;
  phoneDialogOpen: boolean;
  editingPhone: Phone | null;
  sellingPhone: Phone | null;
  deletingPhone: Phone | null;
  sellerSettingsOpen: boolean;
  sellerProfile: SellerProfile;

  loadSystemStatus: () => Promise<SystemStatus | null>;
  loadAll: (monthOverride?: string) => Promise<void>;
  setSelectedMonth: (month: string) => Promise<void>;
  createPhone: (input: CreatePhoneInput) => Promise<boolean>;
  updatePhone: (id: number, input: UpdatePhoneInput) => Promise<boolean>;
  sellPhone: (id: number, input: SellPhoneInput) => Promise<boolean>;
  cancelSale: (id: number) => Promise<boolean>;
  deletePhone: (id: number) => Promise<boolean>;

  setStockSearch: (value: string) => void;
  setBrandFilter: (value: string) => void;
  setStorageFilter: (value: string) => void;
  resetStockFilters: () => void;
  setSoldSearch: (value: string) => void;
  setSoldScope: (scope: SoldScope) => void;
  setActiveTab: (tab: ActiveTab) => void;

  openDetailDialog: (phone: Phone) => void;
  closeDetailDialog: () => void;
  triggerPrintContract: (phone: Phone) => void;
  clearPrintingPhone: () => void;
  openCreateDialog: () => void;
  openEditDialog: (phone: Phone) => void;
  closePhoneDialog: () => void;
  openSellDialog: (phone: Phone) => void;
  closeSellDialog: () => void;
  openDeleteDialog: (phone: Phone) => void;
  closeDeleteDialog: () => void;
  openSellerSettings: () => void;
  closeSellerSettings: () => void;
  saveSellerProfile: (profile: SellerProfile) => void;
}

const initialMonth = getCurrentMonth();

export const usePhoneStore = create<PhoneStoreState>((set, get) => ({
  phones: [],
  summary: createEmptySummary(initialMonth),
  history: [],
  systemStatus: null,
  selectedMonth: initialMonth,
  isLoading: false,
  isSubmitting: false,
  error: null,

  stockSearch: "",
  brandFilter: "all",
  storageFilter: "all",
  soldSearch: "",
  soldScope: "month",
  activeTab: "stock",

  detailPhone: null,
  printingPhone: null,
  phoneDialogOpen: false,
  editingPhone: null,
  sellingPhone: null,
  deletingPhone: null,
  sellerSettingsOpen: false,
  sellerProfile: loadSellerProfile(),

  loadSystemStatus: async () => {
    try {
      const status = await api.getSystemStatus();
      set({ systemStatus: status });
      return status;
    } catch (err) {
      notifyError("getSystemStatus", err);
      return null;
    }
  },

  loadAll: async (monthOverride) => {
    const targetMonth = monthOverride ?? get().selectedMonth;
    set({ isLoading: true, error: null });
    try {
      const status = await api.getSystemStatus();
      if (status.dbStatus !== "HEALTHY") {
        set({
          systemStatus: status,
          phones: [],
          summary: createEmptySummary(targetMonth),
          history: [],
          error: status.startupError?.message ?? "Veritabanı kullanılamıyor",
          isLoading: false,
        });
        return;
      }

      const [phones, summary, history] = await Promise.all([
        api.listPhones(),
        api.getMonthlySummary(targetMonth),
        api.listMonthlyHistory(),
      ]);
      const openDetail = get().detailPhone;
      const syncedDetail = openDetail
        ? phones.find((p) => p.id === openDetail.id) ?? null
        : null;
      set({
        systemStatus: status,
        phones,
        summary,
        history,
        selectedMonth: targetMonth,
        detailPhone: syncedDetail,
        isLoading: false,
      });
    } catch (err) {
      const message = notifyError(`loadAll (${targetMonth})`, err);
      set({ error: message, isLoading: false });
    }
  },

  setSelectedMonth: async (month) => {
    set({ selectedMonth: month });
    try {
      const summary = await api.getMonthlySummary(month);
      set({ summary });
    } catch (err) {
      notifyError(`setSelectedMonth (${month})`, err);
    }
  },

  createPhone: async (input) => {
    set({ isSubmitting: true });
    try {
      await api.createPhone(input);
      await get().loadAll();
      set({
        isSubmitting: false,
        phoneDialogOpen: false,
        editingPhone: null,
      });
      toast.success("Telefon stoğa eklendi");
      return true;
    } catch (err) {
      set({ isSubmitting: false });
      notifyError("createPhone", err);
      return false;
    }
  },

  updatePhone: async (id, input) => {
    set({ isSubmitting: true });
    try {
      await api.updatePhone(id, input);
      await get().loadAll();
      set({
        isSubmitting: false,
        phoneDialogOpen: false,
        editingPhone: null,
      });
      toast.success("Telefon bilgileri güncellendi");
      return true;
    } catch (err) {
      set({ isSubmitting: false });
      notifyError(`updatePhone (${id})`, err);
      return false;
    }
  },

  sellPhone: async (id, input) => {
    const wasSold = get().sellingPhone?.status === "SOLD";
    set({ isSubmitting: true });
    try {
      await api.sellPhone(id, input);
      await get().loadAll();
      set({ isSubmitting: false, sellingPhone: null });
      toast.success(
        wasSold ? "Satış bilgileri güncellendi" : "Telefon satışı kaydedildi",
      );
      return true;
    } catch (err) {
      set({ isSubmitting: false });
      notifyError(`sellPhone (${id})`, err);
      return false;
    }
  },

  cancelSale: async (id) => {
    set({ isSubmitting: true });
    try {
      await api.cancelSale(id);
      await get().loadAll();
      set({ isSubmitting: false });
      toast.success("Satış geri alındı, cihaz tekrar stoğa eklendi");
      return true;
    } catch (err) {
      set({ isSubmitting: false });
      notifyError(`cancelSale (${id})`, err);
      return false;
    }
  },

  deletePhone: async (id) => {
    set({ isSubmitting: true });
    try {
      await api.deletePhone(id);
      await get().loadAll();
      set({ isSubmitting: false, deletingPhone: null, detailPhone: null });
      toast.success("Telefon kaydı silindi");
      return true;
    } catch (err) {
      set({ isSubmitting: false });
      notifyError(`deletePhone (${id})`, err);
      return false;
    }
  },

  setStockSearch: (stockSearch) => set({ stockSearch }),
  setBrandFilter: (brandFilter) => set({ brandFilter }),
  setStorageFilter: (storageFilter) => set({ storageFilter }),
  resetStockFilters: () =>
    set({ stockSearch: "", brandFilter: "all", storageFilter: "all" }),
  setSoldSearch: (soldSearch) => set({ soldSearch }),
  setSoldScope: (soldScope) => set({ soldScope }),
  setActiveTab: (activeTab) => set({ activeTab }),

  openDetailDialog: (phone) => set({ detailPhone: phone }),
  closeDetailDialog: () => set({ detailPhone: null }),
  triggerPrintContract: (phone) => {
    void logInfo(
      `Satış sözleşmesi yazdırılıyor: id=${phone.id}, IMEI=${phone.imei}`,
    );
    set({ printingPhone: phone, detailPhone: null });
    requestAnimationFrame(() => {
      requestAnimationFrame(() => {
        window.print();
      });
    });
  },
  clearPrintingPhone: () => set({ printingPhone: null }),
  openCreateDialog: () =>
    set({ phoneDialogOpen: true, editingPhone: null }),
  openEditDialog: (phone) =>
    set({ phoneDialogOpen: true, editingPhone: phone }),
  closePhoneDialog: () =>
    set({ phoneDialogOpen: false, editingPhone: null }),
  openSellDialog: (phone) => set({ sellingPhone: phone }),
  closeSellDialog: () => set({ sellingPhone: null }),
  openDeleteDialog: (phone) => set({ deletingPhone: phone }),
  closeDeleteDialog: () => set({ deletingPhone: null }),
  openSellerSettings: () => set({ sellerSettingsOpen: true }),
  closeSellerSettings: () => set({ sellerSettingsOpen: false }),
  saveSellerProfile: (profile) => {
    const clean: SellerProfile = {
      firstName: profile.firstName.trim(),
      lastName: profile.lastName.trim(),
      tc: profile.tc.trim(),
    };
    persistSellerProfile(clean);
    set({ sellerProfile: clean, sellerSettingsOpen: false });
    toast.success("Satıcı bilgileri kaydedildi");
  },
}));
