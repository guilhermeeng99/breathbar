/**
 * The only import point for icons (SPEC-0009 §3.10): lucide-react, tree-shaken.
 * Icons are decorative (`aria-hidden`); the button text names the action.
 * `AppWindow` (rows without a bundle) and `Ellipsis` ("Outros apps") are
 * SPEC-0011's; `EyeOff` (the "places I can't see" row) is SPEC-0019's.
 * SPEC-0025 adds the footer's icon buttons, the Settings sidebar's icons and
 * the onboarding's privacy line (`Lock`), and one glyph per storage category
 * (`Trash2` … `Mail`, the Storage card's rows).
 */
export {
  Activity,
  AppWindow,
  Archive,
  Bell,
  Check,
  ChevronDown,
  ChevronRight,
  Container,
  Download,
  Ellipsis,
  EyeOff,
  FolderCode,
  FolderOpen,
  Hammer,
  HardDrive,
  History,
  Info,
  Lock,
  Mail,
  Package,
  PanelTop,
  Power,
  RefreshCw,
  Settings,
  SlidersHorizontal,
  Smartphone,
  Trash2,
} from "lucide-react";
