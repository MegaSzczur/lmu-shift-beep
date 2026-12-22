#![allow(non_snake_case, dead_code)]

pub const TELEMETRY_MAP_NAME: &str = "$rFactor2SMMP_Telemetry$";
pub const SCORING_MAP_NAME: &str = "$rFactor2SMMP_Scoring$";
pub const MAX_MAPPED_VEHICLES: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u8)]
pub enum RF2GamePhase {
    Garage = 0,
    WarmUp = 1,
    GridWalk = 2,
    Formation = 3,
    Countdown = 4,
    GreenFlag = 5,
    FullCourseYellow = 6,
    SessionStopped = 7,
    SessionOver = 8,
    PausedOrHeartbeat = 9,
}

impl RF2GamePhase {
    pub fn from_byte(v: u8) -> Self {
        match v {
            0 => Self::Garage,
            1 => Self::WarmUp,
            2 => Self::GridWalk,
            3 => Self::Formation,
            4 => Self::Countdown,
            5 => Self::GreenFlag,
            6 => Self::FullCourseYellow,
            7 => Self::SessionStopped,
            8 => Self::SessionOver,
            _ => Self::PausedOrHeartbeat,
        }
    }

    pub fn is_active_driving(self) -> bool {
        matches!(
            self,
            Self::WarmUp
                | Self::Formation
                | Self::Countdown
                | Self::GreenFlag
                | Self::FullCourseYellow
        )
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Garage => "Garage",
            Self::WarmUp => "WarmUp",
            Self::GridWalk => "Grid Walk",
            Self::Formation => "Formation",
            Self::Countdown => "Countdown",
            Self::GreenFlag => "Green Flag",
            Self::FullCourseYellow => "FCY",
            Self::SessionStopped => "Stopped",
            Self::SessionOver => "Session Over",
            Self::PausedOrHeartbeat => "Paused",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(i8)]
pub enum RF2Control {
    Nobody = -1,
    Player = 0,
    AI = 1,
    Remote = 2,
    Replay = 3,
}

impl RF2Control {
    pub fn from_i8(v: i8) -> Self {
        match v {
            0 => Self::Player,
            1 => Self::AI,
            2 => Self::Remote,
            3 => Self::Replay,
            _ => Self::Nobody,
        }
    }
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2Wheel {
    pub mSuspensionDeflection: f64,
    pub mRideHeight: f64,
    pub mSuspForce: f64,
    pub mBrakeTemp: f64,
    pub mBrakePressure: f64,
    pub mRotation: f64,
    pub mLateralPatchVel: f64,
    pub mLongitudinalPatchVel: f64,
    pub mLateralGroundVel: f64,
    pub mLongitudinalGroundVel: f64,
    pub mCamber: f64,
    pub mLateralForce: f64,
    pub mLongitudinalForce: f64,
    pub mTireLoad: f64,
    pub mGripFract: f64,
    pub mPressure: f64,
    pub mTemperature: [f64; 3],
    pub mWear: f64,
    pub mTerrainName: [u8; 16],
    pub mSurfaceType: u8,
    pub mFlat: u8,
    pub mDetached: u8,
    pub mStaticUndeflectedRadius: u8,
    pub mVerticalTireDeflection: f64,
    pub mWheelYLocation: f64,
    pub mToe: f64,
    pub mTireCarcassTemperature: f64,
    pub mTireInnerLayerTemperature: [f64; 3],
    pub mExpansion: [u8; 24],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2VehicleTelemetry {
    pub mID: i32,
    pub mDeltaTime: f64,
    pub mElapsedTime: f64,
    pub mLapNumber: i32,
    pub mLapStartET: f64,
    pub mVehicleName: [u8; 64],
    pub mTrackName: [u8; 64],
    pub mPos: RF2Vec3,
    pub mLocalVel: RF2Vec3,
    pub mLocalAccel: RF2Vec3,
    pub mOri: [RF2Vec3; 3],
    pub mLocalRot: RF2Vec3,
    pub mLocalRotAccel: RF2Vec3,
    pub mGear: i32,
    pub mEngineRPM: f64,
    pub mEngineWaterTemp: f64,
    pub mEngineOilTemp: f64,
    pub mClutchRPM: f64,
    pub mUnfilteredThrottle: f64,
    pub mUnfilteredBrake: f64,
    pub mUnfilteredSteering: f64,
    pub mUnfilteredClutch: f64,
    pub mFilteredThrottle: f64,
    pub mFilteredBrake: f64,
    pub mFilteredSteering: f64,
    pub mFilteredClutch: f64,
    pub mSteeringShaftTorque: f64,
    pub mFront3rdDeflection: f64,
    pub mRear3rdDeflection: f64,
    pub mFrontWingHeight: f64,
    pub mFrontRideHeight: f64,
    pub mRearRideHeight: f64,
    pub mDrag: f64,
    pub mFrontDownforce: f64,
    pub mRearDownforce: f64,
    pub mFuel: f64,
    pub mEngineMaxRPM: f64,
    pub mScheduledStops: u8,
    pub mOverheating: u8,
    pub mDetached: u8,
    pub mHeadlights: u8,
    pub mDentSeverity: [u8; 8],
    pub mLastImpactET: f64,
    pub mLastImpactMagnitude: f64,
    pub mLastImpactPos: RF2Vec3,
    pub mEngineTorque: f64,
    pub mCurrentSector: i32,
    pub mSpeedLimiter: u8,
    pub mMaxGears: u8,
    pub mFrontTireCompoundIndex: u8,
    pub mRearTireCompoundIndex: u8,
    pub mFuelCapacity: f64,
    pub mFrontFlapActivated: u8,
    pub mRearFlapActivated: u8,
    pub mRearFlapLegalStatus: u8,
    pub mIgnitionStarter: u8,
    pub mFrontTireCompoundName: [u8; 18],
    pub mRearTireCompoundName: [u8; 18],
    pub mSpeedLimiterAvailable: u8,
    pub mAntiStallActivated: u8,
    pub mUnused: [u8; 2],
    pub mVisualSteeringWheelRange: f32,
    pub mRearBrakeBias: f64,
    pub mTurboBoostPressure: f64,
    pub mPhysicsToGraphicsOffset: [f32; 3],
    pub mPhysicalSteeringWheelRange: f32,
    pub mBatteryChargeFraction: f64,
    pub mElectricBoostMotorTorque: f64,
    pub mElectricBoostMotorRPM: f64,
    pub mElectricBoostMotorTemperature: f64,
    pub mElectricBoostWaterTemperature: f64,
    pub mElectricBoostMotorState: u8,
    pub mExpansion: [u8; 111],
    pub mWheels: [RF2Wheel; 4],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2ScoringInfo {
    pub mTrackName: [u8; 64],
    pub mSession: i32,
    pub mCurrentET: f64,
    pub mEndET: f64,
    pub mMaxLaps: i32,
    pub mLapDist: f64,
    pub pointer1: [u8; 8],
    pub mNumVehicles: i32,
    pub mGamePhase: u8,
    pub mYellowFlagState: i8,
    pub mSectorFlag: [i8; 3],
    pub mStartLight: u8,
    pub mNumRedLights: u8,
    pub mInRealtime: u8,
    pub mPlayerName: [u8; 32],
    pub mPlrFileName: [u8; 64],
    pub mDarkCloud: f64,
    pub mRaining: f64,
    pub mAmbientTemp: f64,
    pub mTrackTemp: f64,
    pub mWind: RF2Vec3,
    pub mMinPathWetness: f64,
    pub mMaxPathWetness: f64,
    pub mGameMode: u8,
    pub mIsPasswordProtected: u8,
    pub mServerPort: u16,
    pub mServerPublicIP: u32,
    pub mMaxPlayers: i32,
    pub mServerName: [u8; 32],
    pub mStartET: f32,
    pub mAvgPathWetness: f64,
    pub mExpansion: [u8; 200],
    pub pointer2: [u8; 8],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2VehicleScoring {
    pub mID: i32,
    pub mDriverName: [u8; 32],
    pub mVehicleName: [u8; 64],
    pub mTotalLaps: i16,
    pub mSector: i8,
    pub mFinishStatus: i8,
    pub mLapDist: f64,
    pub mPathLateral: f64,
    pub mTrackEdge: f64,
    pub mBestSector1: f64,
    pub mBestSector2: f64,
    pub mBestLapTime: f64,
    pub mLastSector1: f64,
    pub mLastSector2: f64,
    pub mLastLapTime: f64,
    pub mCurSector1: f64,
    pub mCurSector2: f64,
    pub mNumPitstops: i16,
    pub mNumPenalties: i16,
    pub mIsPlayer: u8,
    pub mControl: i8,
    pub mInPits: u8,
    pub mPlace: u8,
    pub mVehicleClass: [u8; 32],
    pub mTimeBehindNext: f64,
    pub mLapsBehindNext: i32,
    pub mTimeBehindLeader: f64,
    pub mLapsBehindLeader: i32,
    pub mLapStartET: f64,
    pub mPos: RF2Vec3,
    pub mLocalVel: RF2Vec3,
    pub mLocalAccel: RF2Vec3,
    pub mOri: [RF2Vec3; 3],
    pub mLocalRot: RF2Vec3,
    pub mLocalRotAccel: RF2Vec3,
    pub mHeadlights: u8,
    pub mPitState: u8,
    pub mServerScored: u8,
    pub mIndividualPhase: u8,
    pub mQualification: i32,
    pub mTimeIntoLap: f64,
    pub mEstimatedLapTime: f64,
    pub mPitGroup: [u8; 24],
    pub mFlag: u8,
    pub mUnderYellow: u8,
    pub mCountLapFlag: u8,
    pub mInGarageStall: u8,
    pub mUpgradePack: [u8; 16],
    pub mPitLapDist: f32,
    pub mBestLapSector1: f32,
    pub mBestLapSector2: f32,
    pub mExpansion: [u8; 48],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2Telemetry {
    pub mVersionUpdateBegin: u32,
    pub mVersionUpdateEnd: u32,
    pub mBytesUpdatedHint: i32,
    pub mNumVehicles: i32,
    pub mVehicles: [RF2VehicleTelemetry; MAX_MAPPED_VEHICLES],
}

#[repr(C, packed(4))]
#[derive(Clone, Copy)]
pub struct RF2Scoring {
    pub mVersionUpdateBegin: u32,
    pub mVersionUpdateEnd: u32,
    pub mBytesUpdatedHint: i32,
    pub mScoringInfo: RF2ScoringInfo,
    pub mVehicles: [RF2VehicleScoring; MAX_MAPPED_VEHICLES],
}

pub fn decode_c_string(bytes: &[u8]) -> String {
    let end = bytes.iter().position(|&b| b == 0).unwrap_or(bytes.len());
    bytes[..end]
        .iter()
        .map(|&b| b as char)
        .collect::<String>()
        .trim()
        .to_string()
}
