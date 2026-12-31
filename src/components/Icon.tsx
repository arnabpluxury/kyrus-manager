import type { ComponentType } from "react";
import {
  AppWindow,
  Broom,
  CalendarCheck,
  ChartLineUp,
  Circuitry,
  Cpu,
  Desktop,
  Fire,
  Flame,
  Gauge,
  GearSix,
  GlobeHemisphereWest,
  GraphicsCard,
  HardDrive,
  HardDrives,
  Lightning,
  ListChecks,
  Memory,
  Minus,
  MonitorPlay,
  Network,
  RocketLaunch,
  ShieldCheck,
  SlidersHorizontal,
  SquaresFour,
  Thermometer,
  TreeStructure,
  UsersThree,
  Wrench,
  X,
  ArrowSquareOut,
  CloudArrowDown,
  ArrowsClockwise,
} from "@phosphor-icons/react";
import type { IconProps } from "@phosphor-icons/react";
import brand from "../assets/kyrus-logo.png";

const PHOSPHOR_MAP = {
  overview: SquaresFour,
  storage: HardDrives,
  treemap: TreeStructure,
  cleanup: Broom,
  apps: AppWindow,
  processes: ListChecks,
  performance: ChartLineUp,
  gpu: GraphicsCard,
  hardware: Circuitry,
  sensors: Thermometer,
  dxdiag: MonitorPlay,
  benchmarks: Flame,
  hardwareTools: Wrench,
  power: Lightning,
  services: GearSix,
  startup: RocketLaunch,
  users: UsersThree,
  scheduler: CalendarCheck,
  firewall: Fire,
  network: GlobeHemisphereWest,
  control: SlidersHorizontal,
  cpu: Cpu,
  memory: Memory,
  processesMark: Gauge,
  networkPulse: Network,
  storageMark: HardDrives,
  drive: HardDrive,
  graphics: GraphicsCard,
  shield: ShieldCheck,
  display: Desktop,
  networkNodes: ArrowsClockwise,
  winMinus: Minus,
  winMaximize: ArrowSquareOut,
  winClose: X,
  update: CloudArrowDown,
} as const satisfies Record<string, ComponentType<IconProps>>;

export type IconName = "brand" | keyof typeof PHOSPHOR_MAP;

export function Icon({
  name,
  size = 18,
}: {
  name: IconName;
  size?: 14 | 16 | 18 | 20 | 28;
}) {
  if (name === "brand") {
    return (
      <span className={`icon-wrap s-${size} brand-raw`} aria-hidden="true">
        <img src={brand} alt="" width={size} height={size} draggable={false} />
      </span>
    );
  }

  const Comp = PHOSPHOR_MAP[name];
  const isWin = name === "winMinus" || name === "winMaximize" || name === "winClose";
  return (
    <span className={`icon-wrap s-${size}`} aria-hidden="true">
      <Comp size={size} weight={isWin ? "bold" : "duotone"} />
    </span>
  );
}
