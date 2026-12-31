export type DriveInfo = {
  name: string;
  mountPoint: string;
  fileSystem: string;
  totalBytes: number;
  usedBytes: number;
  freeBytes: number;
  usedPercent: number;
  isRemovable: boolean;
  driveType: string;
};

export type StorageEntry = {
  path: string;
  name: string;
  sizeBytes: number;
  isDir: boolean;
  category: string;
  modified?: number | null;
  extension?: string | null;
};

export type StorageScanResult = {
  root: string;
  entries: StorageEntry[];
  totalScannedBytes: number;
  fileCount: number;
  dirCount: number;
  elapsedMs: number;
  truncated: boolean;
  inaccessibleCount?: number;
  driveUsedBytes?: number | null;
  driveTotalBytes?: number | null;
  driveFreeBytes?: number | null;
  unaccountedBytes?: number | null;
  deep?: boolean;
};

export type LargeFile = {
  path: string;
  name: string;
  sizeBytes: number;
  category: string;
  extension?: string | null;
};

export type EnvVar = { name: string; value: string; scope: string };
export type PowerPlan = { guid: string; name: string; active: boolean };
export type EventEntry = {
  time: string;
  level: string;
  source: string;
  eventId: string;
  message: string;
};

export type TempCandidate = {
  path: string;
  name: string;
  sizeBytes: number;
  category: string;
  ageDays: number;
  safeToDelete: boolean;
};

export type ProcessInfo = {
  pid: number;
  name: string;
  cpuUsage: number;
  memoryBytes: number;
  virtualMemoryBytes: number;
  diskReadBytes: number;
  diskWriteBytes: number;
  status: string;
  user: string;
  path?: string | null;
  parentPid?: number | null;
  threadCount: number;
  startTime?: number | null;
  elevated: boolean;
};

export type PerformanceSnapshot = {
  cpuUsage: number;
  cpuCores: number;
  frequencyMhz?: number | null;
  memoryTotal: number;
  memoryUsed: number;
  memoryAvailable: number;
  swapTotal: number;
  swapUsed: number;
  diskReadBytesPerSec: number;
  diskWriteBytesPerSec: number;
  networkRxBytesPerSec: number;
  networkTxBytesPerSec: number;
  processCount: number;
  uptimeSeconds: number;
  hostname: string;
  osName: string;
  osVersion: string;
  cpuBrand: string;
};

export type InstalledApp = {
  id: string;
  name: string;
  publisher?: string | null;
  version?: string | null;
  installDate?: string | null;
  installLocation?: string | null;
  uninstallString?: string | null;
  quietUninstallString?: string | null;
  estimatedSizeBytes?: number | null;
  iconBase64?: string | null;
  source: string;
  architecture: string;
};

export type ServiceInfo = {
  name: string;
  displayName: string;
  status: string;
  startType: string;
  description?: string | null;
  binaryPath?: string | null;
  iconBase64?: string | null;
  pid?: number | null;
};

export type StartupItem = {
  name: string;
  command: string;
  location: string;
  enabled: boolean;
  publisher?: string | null;
};

export type SpacePrediction = {
  currentFreeBytes: number;
  reclaimableBytes: number;
  freeAfterBytes: number;
  usedAfterPercent: number;
  drive: string;
  items: { label: string; path?: string | null; bytes: number; kind: string }[];
};

export type AdminStatus = {
  elevated: boolean;
  username: string;
  computerName: string;
};

export type ControlAction = {
  id: string;
  title: string;
  description: string;
  group: string;
};

export type TreemapNode = {
  name: string;
  path: string;
  sizeBytes: number;
  isDir: boolean;
  children: TreemapNode[];
};

export type GpuInfo = {
  name: string;
  adapterRamBytes?: number | null;
  driverVersion?: string | null;
  driverDate?: string | null;
  videoProcessor?: string | null;
  status?: string | null;
  pnpDeviceId?: string | null;
  vendor: string;
};

export type NvidiaGpu = {
  index: string;
  name: string;
  utilizationGpu?: string | null;
  utilizationMem?: string | null;
  memoryTotal?: string | null;
  memoryUsed?: string | null;
  temperature?: string | null;
  powerDraw?: string | null;
  powerLimit?: string | null;
  fanSpeed?: string | null;
  clocksGraphics?: string | null;
};

export type FirewallProfile = {
  name: string;
  state: string;
  inbound: string;
  outbound: string;
};

export type FirewallRule = {
  name: string;
  enabled: string;
  direction: string;
  profiles: string;
  action: string;
};

export type ScheduledTask = {
  name: string;
  status: string;
  nextRun: string;
  lastRun: string;
  lastResult: string;
  author: string;
  taskToRun: string;
  scheduleType: string;
};

export type NetworkAdapter = {
  name: string;
  receivedBytes: number;
  transmittedBytes: number;
  packetsReceived: number;
  packetsTransmitted: number;
  errorsOnReceived: number;
  errorsOnTransmitted: number;
};

export type UserSession = {
  username: string;
  sessionName: string;
  id: string;
  state: string;
  idleTime: string;
  logonTime: string;
};

export type PhysicalDisk = {
  number: number;
  friendlyName: string;
  sizeBytes: number;
  partitionStyle: string;
  operationalStatus: string;
  healthStatus: string;
  busType: string;
  isSystem: boolean;
  isBoot: boolean;
};

export type DiskPartition = {
  diskNumber: number;
  partitionNumber: number;
  driveLetter: string;
  sizeBytes: number;
  partitionType: string;
  isSystem: boolean;
  isBoot: boolean;
  isActive: boolean;
  gptType: string;
};

export type VolumeInfo = {
  driveLetter: string;
  label: string;
  fileSystem: string;
  sizeBytes: number;
  freeBytes: number;
  healthStatus: string;
  driveType: string;
};

export type DiskInventory = {
  disks: PhysicalDisk[];
  partitions: DiskPartition[];
  volumes: VolumeInfo[];
};

export type DeviceEntry = {
  instanceId: string;
  name: string;
  class: string;
  status: string;
  present: boolean;
  problem: string;
  manufacturer: string;
};

export type SystemAbout = {
  computerName: string;
  userName: string;
  osName: string;
  osVersion: string;
  osBuild: string;
  manufacturer: string;
  model: string;
  processor: string;
  totalMemoryBytes: number;
  systemType: string;
  biosVersion: string;
  domain: string;
  installDate: string;
  lastBoot: string;
};

export type EventLogEntry = {
  time: string;
  level: string;
  logName: string;
  source: string;
  eventId: string;
  message: string;
};

export type BloatItem = {
  id: string;
  name: string;
  kind: string;
  publisher: string;
  version: string;
  sizeBytes: number;
  reason: string;
  severity: string;
  removable: boolean;
  provisioned: boolean;
  path: string;
  details: string;
};

export type BloatScanResult = {
  items: BloatItem[];
  scannedPackages: number;
  threatCount: number;
  bloatCount: number;
  reclaimableBytes: number;
  elevated: boolean;
  notes: string[];
};

export type UpdateInfo = {
  currentVersion: string;
  latestVersion: string;
  hasUpdate: boolean;
  releaseName: string;
  notes: string;
  publishedAt: string;
  releaseUrl: string;
  assetName?: string | null;
  assetUrl?: string | null;
  assetSize?: number | null;
};

export type CpuZSpec = {
  name: string;
  vendor: string;
  caption: string;
  socket: string;
  architecture: string;
  physicalCores: number;
  logicalThreads: number;
  baseClockMhz: number;
  currentClockMhz: number;
  l2CacheKb: number;
  l3CacheKb: number;
  voltageV?: number | null;
  virtualization: boolean;
  instructions: string[];
};

export type MainboardSpec = {
  manufacturer: string;
  product: string;
  version: string;
  serial: string;
  biosVendor: string;
  biosVersion: string;
  biosDate: string;
  smbiosVersion: string;
};

export type CpuSiliconDetails = {
  codename: string;
  processNm: string;
  maxTdpW?: number | null;
  family: number;
  model: number;
  stepping: number;
  extFamily: number;
  extModel: number;
  microcode: string;
  busSpeedMhz: number;
  multiplier: string;
  l1DataDesc: string;
  l1InstDesc: string;
  l2Desc: string;
  l3Desc: string;
  allInstructions: string[];
};

export type GpuZDeepSpec = {
  name: string;
  vendor: string;
  gpuCode: string;
  processNm: string;
  dieSizeMm2: string;
  transistors: string;
  releaseDate: string;
  biosVersion: string;
  deviceId: string;
  busLocation: string;
  pcieInterface: string;
  ropsTmus: string;
  shaders: string;
  directxSupport: string;
  pixelFillrate: string;
  textureFillrate: string;
  memoryType: string;
  memorySizeMb: number;
  busWidth: string;
  bandwidthGbps: string;
  driverVersion: string;
  driverDate: string;
  gpuClockMhz?: number | null;
  boostClockMhz?: number | null;
  memClockMhz?: number | null;
  powerLimitW?: number | null;
  powerMinW?: number | null;
  powerMaxW?: number | null;
  tempLimitC?: number | null;
  memCtrlLoadPct?: number | null;
  videoEngineLoadPct?: number | null;
  resizableBar: string;
  capabilities: string[];
  upscalerSupport: string[];
};

export type RamStick = {
  slot: string;
  bank: string;
  manufacturer: string;
  partNumber: string;
  capacityBytes: number;
  speedMhz: number;
  configuredMhz: number;
  memoryType: string;
  formFactor: string;
  voltageMv?: number | null;
  serialNumber?: string;
};

export type DiskHealthInfo = {
  model: string;
  serial: string;
  firmware: string;
  busType: string;
  mediaType: string;
  sizeBytes: number;
  healthStatus: string;
  operationalStatus: string;
  temperatureC?: number | null;
  temperatureMaxC?: number | null;
  wearPercent?: number | null;
  powerOnHours?: number | null;
  readErrors?: number | null;
  writeErrors?: number | null;
};

export type SoundDeviceSpec = {
  name: string;
  manufacturer: string;
  status: string;
};

export type DisplaySpec = {
  name: string;
  vendor: string;
  videoProcessor: string;
  vramBytes?: number | null;
  resolution: string;
  refreshHz?: number | null;
  driverVersion: string;
  driverDate: string;
  status: string;
  pnpId: string;
};

export type HardwareSuite = {
  cpu: CpuZSpec;
  cpuSilicon?: CpuSiliconDetails;
  gpuz?: GpuZDeepSpec;
  mainboard: MainboardSpec;
  ramSticks: RamStick[];
  ramChannelMode?: string;
  totalRamBytes: number;
  ramSlotsTotal: number;
  disks: DiskHealthInfo[];
  displays: DisplaySpec[];
  soundDevices: SoundDeviceSpec[];
  directxVersion: string;
  osCaption: string;
  osBuild: string;
  pagefileMb: number;
};

export type SensorReading = {
  id: string;
  group: string;
  name: string;
  kind: string;
  unit: string;
  current: number;
  min: number;
  max: number;
  warnAbove?: number | null;
  critAbove?: number | null;
};

export type SensorSnapshot = {
  readings: SensorReading[];
  sources: string[];
  note: string;
};

export type JobInfo = {
  id: string;
  kind: string;
  status: "running" | "paused" | "completed" | "cancelled" | "failed" | "reverted" | string;
  title: string;
  detail: string;
  percent: number;
  indeterminate: boolean;
  current: number;
  total: number;
  bytes: number;
  canPause: boolean;
  canCancel: boolean;
  canRevert: boolean;
  startedAt: number;
  elapsedMs: number;
};

export type CoreScore = {
  coreIndex: number;
  score: number;
  gops: number;
};

export type CpuBenchResult = {
  singleCoreScore: number;
  multiCoreScore: number;
  mpRatio: number;
  singleGops: number;
  multiGops: number;
  threadsUsed: number;
  perCore: CoreScore[];
  elapsedMs: number;
};

export type RamBenchResult = {
  readGbps: number;
  writeGbps: number;
  copyGbps: number;
  latencyNs: number;
  bufferMb: number;
  score: number;
  elapsedMs: number;
};

export type DiskBenchResult = {
  drive: string;
  seqReadMbps: number;
  seqWriteMbps: number;
  rnd4kReadMbps: number;
  rnd4kWriteMbps: number;
  rnd4kReadIops: number;
  rnd4kWriteIops: number;
  score: number;
  unbufferedRead: boolean;
  elapsedMs: number;
};

export type StressStatus = {
  active: boolean;
  threads: number;
  elapsedSec: number;
  totalGops: number;
};

export type NativeGpuBenchConfig = {
  scene:
    | "vice-neon-city"
    | "alpine-sunlit-valley"
    | "rt-chrome-gallery"
    | "furmark-donut"
    | "furmark-knot"
    | "geometry-storm";
  width: number;
  height: number;
  fullscreen: boolean;
  durationSec: number | null;
  api: "auto" | "dx12" | "vulkan";
  thermalCutoffC: number;
  textureQuality?: number;
  meshQuality?: number;
  rayTracing?: number;
  rayReconstruction?: boolean;
  volumetrics?: number;
  reflections?: number;
  upscalerPreset?: "native" | "quality" | "balanced" | "performance" | "ultra-perf";
  furShells?: number;
};

export type NativeGpuBenchTick = {
  eventType: string;
  scene: string;
  api: string;
  adapterName: string;
  presentMode: string;
  width: number;
  height: number;
  renderWidth?: number;
  renderHeight?: number;
  fullscreen: boolean;
  fps: number;
  avgFps: number;
  minFps: number;
  maxFps: number;
  onePercentLow: number;
  pointOnePercentLow: number;
  frameTimeMs: number;
  frames: number;
  elapsedSec: number;
  durationSec?: number | null;
  score: number;
  gpuTempC?: number | null;
  peakTempC?: number | null;
  gpuLoadPct?: number | null;
  powerW?: number | null;
  powerLimitW?: number | null;
  peakPowerW?: number | null;
  clockMhz?: number | null;
  peakClockMhz?: number | null;
  vramUsedMb?: number | null;
  vramTotalMb?: number | null;
  fanPct?: number | null;
  thermalCutoffTripped: boolean;
};

export type LocalLlmEndpoint = {
  runtime: string;
  baseUrl: string;
  models: string[];
};

export type LlmBenchResult = {
  mode: string;
  modelName: string;
  modelSizeMb: number;
  promptEvalTps: number;
  decodeTps: number;
  ttftMs: number;
  agentTurnMs: number;
  weightBandwidthGbps: number;
  tokensGenerated: number;
  score: number;
  autoDeleted: boolean;
  elapsedMs: number;
};

export type PingResult = {
  host: string;
  label: string;
  ok: boolean;
  rttMs?: number | null;
  method: string;
};

export type ListeningPort = {
  protocol: string;
  localAddress: string;
  port: number;
  state: string;
  pid: number;
};

export type BatteryHealth = {
  present: boolean;
  acOnline: boolean;
  chargePercent?: number | null;
  status: string;
  designCapacityMwh?: number | null;
  fullChargeCapacityMwh?: number | null;
  wearPercent?: number | null;
  cycleCount?: number | null;
  estimatedRuntimeMin?: number | null;
};

export type ViewId =
  | "overview"
  | "hardware"
  | "sensors"
  | "dxdiag"
  | "benchmarks"
  | "hardwareTools"
  | "storage"
  | "cleanup"
  | "treemap"
  | "diskAnalyzer"
  | "processes"
  | "performance"
  | "gpu"
  | "apps"
  | "services"
  | "startup"
  | "users"
  | "scheduler"
  | "firewall"
  | "network"
  | "systemTools"
  | "adminConsole"
  | "diskManager"
  | "devices"
  | "bloatware"
  | "control";
