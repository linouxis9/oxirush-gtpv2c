gtpv2c_layout! {
    /// STN-SR (§TS 29.280): its octets, which the crate does not split.
    pub struct StnSr<'a> "TS 29.280" { fields { octets "STN-SR": Rest<'a> } }
    /// SRVCC Cause (§TS 29.280): its octets, which the crate does not split.
    pub struct SrvccCause<'a> "TS 29.280" { fields { octets "SRVCC Cause": Rest<'a> } }
    /// IP Address (§8.9): its octets, which the crate does not split.
    pub struct IpAddress<'a> "8.9" { fields { octets "IP Address": Rest<'a> } }
    /// Protocol Configuration Options (PCO) (§8.13): its octets, which the crate does not split.
    pub struct Pco<'a> "8.13" { fields { octets "Protocol Configuration Options (PCO)": SecretRest<'a> } }
    /// Flow Quality of Service (Flow QoS) (§8.16): its octets, which the crate does not split.
    pub struct FlowQualityOfService<'a> "8.16" { fields { octets "Flow Quality of Service (Flow QoS)": Rest<'a> } }
    /// TMSI (§8.23): its octets, which the crate does not split.
    pub struct Tmsi<'a> "8.23" { fields { octets "TMSI": Rest<'a> } }
    /// Global CN-Id (§8.24): its octets, which the crate does not split.
    pub struct GlobalCnId<'a> "8.24" { fields { octets "Global CN-Id": Rest<'a> } }
    /// S103 PDN Data Forwarding Info (S103PDF) (§8.25): its octets, which the crate does not split.
    pub struct S103pdf<'a> "8.25" { fields { octets "S103 PDN Data Forwarding Info (S103PDF)": Rest<'a> } }
    /// S1-U Data Forwarding Info (S1UDF) (§8.26): its octets, which the crate does not split.
    pub struct S1udf<'a> "8.26" { fields { octets "S1-U Data Forwarding Info (S1UDF)": Rest<'a> } }
    /// Procedure Transaction ID (§8.35): its octets, which the crate does not split.
    pub struct ProcedureTransactionId<'a> "8.35" { fields { octets "Procedure Transaction ID": Rest<'a> } }
    /// MM Context (GSM Key and Triplets) (§8.38): its octets, which the crate does not split.
    pub struct MmContextGsmKeyAndTriplets<'a> "8.38" { fields { octets "MM Context (GSM Key and Triplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key, Used Cipher and Quintuplets) (§8.38): its octets, which the crate does not split.
    pub struct MmContextUmtsKeyUsedCipherAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key, Used Cipher and Quintuplets)": SecretRest<'a> } }
    /// MM Context (GSM Key, Used Cipher and Quintuplets) (§8.38): its octets, which the crate does not split.
    pub struct MmContextGsmKeyUsedCipherAndQuintuplets<'a> "8.38" { fields { octets "MM Context (GSM Key, Used Cipher and Quintuplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key and Quintuplets) (§8.38): its octets, which the crate does not split.
    pub struct MmContextUmtsKeyAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key and Quintuplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key, Quadruplets and Quintuplets) (§8.38): its octets, which the crate does not split.
    pub struct MmContextUmtsKeyQuadrupletsAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key, Quadruplets and Quintuplets)": SecretRest<'a> } }
    /// PDU Numbers (§8.40): its octets, which the crate does not split.
    pub struct PduNumbers<'a> "8.40" { fields { octets "PDU Numbers": Rest<'a> } }
    /// P-TMSI (§8.41): its octets, which the crate does not split.
    pub struct PTmsi<'a> "8.41" { fields { octets "P-TMSI": Rest<'a> } }
    /// P-TMSI Signature (§8.42): its octets, which the crate does not split.
    pub struct PTmsiSignature<'a> "8.42" { fields { octets "P-TMSI Signature": Rest<'a> } }
    /// Hop Counter (§8.43): its octets, which the crate does not split.
    pub struct HopCounter<'a> "8.43" { fields { octets "Hop Counter": Rest<'a> } }
    /// Trace Reference (§8.45): its octets, which the crate does not split.
    pub struct TraceReference<'a> "8.45" { fields { octets "Trace Reference": Rest<'a> } }
    /// Complete Request Message (§8.46): its octets, which the crate does not split.
    pub struct CompleteRequestMessage<'a> "8.46" { fields { octets "Complete Request Message": SecretRest<'a> } }
    /// GUTI (§8.47): its octets, which the crate does not split.
    pub struct Guti<'a> "8.47" { fields { octets "GUTI": Rest<'a> } }
    /// F-Container (§8.48): its octets, which the crate does not split.
    pub struct FContainer<'a> "8.48" { fields { octets "F-Container": SecretRest<'a> } }
    /// F-Cause (§8.49): its octets, which the crate does not split.
    pub struct FCause<'a> "8.49" { fields { octets "F-Cause": Rest<'a> } }
    /// PLMN ID (§8.50): its octets, which the crate does not split.
    pub struct PlmnId<'a> "8.50" { fields { octets "PLMN ID": Rest<'a> } }
    /// Target Identification (§8.51): its octets, which the crate does not split.
    pub struct TargetIdentification<'a> "8.51" { fields { octets "Target Identification": Rest<'a> } }
    /// Packet Flow ID (§8.53): its octets, which the crate does not split.
    pub struct PacketFlowId<'a> "8.53" { fields { octets "Packet Flow ID": Rest<'a> } }
    /// RAB Context (§8.54): its octets, which the crate does not split.
    pub struct RabContext<'a> "8.54" { fields { octets "RAB Context": Rest<'a> } }
    /// Source RNC PDCP Context Info (§8.55): its octets, which the crate does not split.
    pub struct SourceRncPdcpContextInfo<'a> "8.55" { fields { octets "Source RNC PDCP Context Info": Rest<'a> } }
    /// Source Identification (§8.59): its octets, which the crate does not split.
    pub struct SourceIdentification<'a> "8.59" { fields { octets "Source Identification": Rest<'a> } }
    /// Change Reporting Action (§8.61): its octets, which the crate does not split.
    pub struct ChangeReportingAction<'a> "8.61" { fields { octets "Change Reporting Action": Rest<'a> } }
    /// Channel needed (§8.63): its octets, which the crate does not split.
    pub struct ChannelNeeded<'a> "8.63" { fields { octets "Channel needed": Rest<'a> } }
    /// eMLPP Priority (§8.64): its octets, which the crate does not split.
    pub struct EmlppPriority<'a> "8.64" { fields { octets "eMLPP Priority": Rest<'a> } }
    /// Transaction Identifier (TI) (§8.68): its octets, which the crate does not split.
    pub struct Ti<'a> "8.68" { fields { octets "Transaction Identifier (TI)": Rest<'a> } }
    /// MBMS Session Duration (§8.69): its octets, which the crate does not split.
    pub struct MbmsSessionDuration<'a> "8.69" { fields { octets "MBMS Session Duration": Rest<'a> } }
    /// MBMS Service Area (§8.70): its octets, which the crate does not split.
    pub struct MbmsServiceArea<'a> "8.70" { fields { octets "MBMS Service Area": Rest<'a> } }
    /// MBMS Session Identifier (§8.71): its octets, which the crate does not split.
    pub struct MbmsSessionIdentifier<'a> "8.71" { fields { octets "MBMS Session Identifier": Rest<'a> } }
    /// MBMS Flow Identifier (§8.72): its octets, which the crate does not split.
    pub struct MbmsFlowIdentifier<'a> "8.72" { fields { octets "MBMS Flow Identifier": Rest<'a> } }
    /// MBMS IP Multicast Distribution (§8.73): its octets, which the crate does not split.
    pub struct MbmsIpMulticastDistribution<'a> "8.73" { fields { octets "MBMS IP Multicast Distribution": Rest<'a> } }
    /// MBMS Distribution Acknowledge (§8.74): its octets, which the crate does not split.
    pub struct MbmsDistributionAcknowledge<'a> "8.74" { fields { octets "MBMS Distribution Acknowledge": Rest<'a> } }
    /// RFSP Index (§8.77): its octets, which the crate does not split.
    pub struct RfspIndex<'a> "8.77" { fields { octets "RFSP Index": Rest<'a> } }
    /// User CSG Information (UCI) (§8.75): its octets, which the crate does not split.
    pub struct Uci<'a> "8.75" { fields { octets "User CSG Information (UCI)": Rest<'a> } }
    /// CSG Information Reporting Action (§8.76): its octets, which the crate does not split.
    pub struct CsgInformationReportingAction<'a> "8.76" { fields { octets "CSG Information Reporting Action": Rest<'a> } }
    /// CSG ID (§8.78): its octets, which the crate does not split.
    pub struct CsgId<'a> "8.78" { fields { octets "CSG ID": Rest<'a> } }
    /// CSG Membership Indication (CMI) (§8.79): its octets, which the crate does not split.
    pub struct Cmi<'a> "8.79" { fields { octets "CSG Membership Indication (CMI)": Rest<'a> } }
    /// Service indicator (§8.80): its octets, which the crate does not split.
    pub struct ServiceIndicator<'a> "8.80" { fields { octets "Service indicator": Rest<'a> } }
    /// Detach Type (§8.81): its octets, which the crate does not split.
    pub struct DetachType<'a> "8.81" { fields { octets "Detach Type": Rest<'a> } }
    /// Local Distinguished Name (LDN) (§8.82): its octets, which the crate does not split.
    pub struct Ldn<'a> "8.82" { fields { octets "Local Distinguished Name (LDN)": Rest<'a> } }
    /// MBMS Time to Data Transfer (§8.84): its octets, which the crate does not split.
    pub struct MbmsTimeToDataTransfer<'a> "8.84" { fields { octets "MBMS Time to Data Transfer": Rest<'a> } }
    /// Throttling (§8.85): its octets, which the crate does not split.
    pub struct Throttling<'a> "8.85" { fields { octets "Throttling": Rest<'a> } }
    /// Temporary Mobile Group Identity (TMGI) (§8.89): its octets, which the crate does not split.
    pub struct Tmgi<'a> "8.89" { fields { octets "Temporary Mobile Group Identity (TMGI)": Rest<'a> } }
    /// Additional MM context for SRVCC (§8.90): its octets, which the crate does not split.
    pub struct AdditionalMmContextForSrvcc<'a> "8.90" { fields { octets "Additional MM context for SRVCC": Rest<'a> } }
    /// Additional flags for SRVCC (§8.91): its octets, which the crate does not split.
    pub struct AdditionalFlagsForSrvcc<'a> "8.91" { fields { octets "Additional flags for SRVCC": Rest<'a> } }
    /// MDT Configuration (§8.93): its octets, which the crate does not split.
    pub struct MdtConfiguration<'a> "8.93" { fields { octets "MDT Configuration": Rest<'a> } }
    /// Additional Protocol Configuration Options (APCO) (§8.94): its octets, which the crate does not split.
    pub struct Apco<'a> "8.94" { fields { octets "Additional Protocol Configuration Options (APCO)": SecretRest<'a> } }
    /// Absolute Time of MBMS Data Transfer (§8.95): its octets, which the crate does not split.
    pub struct AbsoluteTimeOfMbmsDataTransfer<'a> "8.95" { fields { octets "Absolute Time of MBMS Data Transfer": Rest<'a> } }
    /// H(e)NB Information Reporting (§8.96): its octets, which the crate does not split.
    pub struct HENbInformationReporting<'a> "8.96" { fields { octets "H(e)NB Information Reporting": Rest<'a> } }
    /// IPv4 Configuration Parameters (IP4CP) (§8.97): its octets, which the crate does not split.
    pub struct Ip4cp<'a> "8.97" { fields { octets "IPv4 Configuration Parameters (IP4CP)": Rest<'a> } }
    /// Change to Report Flags (§8.98): its octets, which the crate does not split.
    pub struct ChangeToReportFlags<'a> "8.98" { fields { octets "Change to Report Flags": Rest<'a> } }
    /// Action Indication (§8.99): its octets, which the crate does not split.
    pub struct ActionIndication<'a> "8.99" { fields { octets "Action Indication": Rest<'a> } }
    /// TWAN Identifier (§8.100): its octets, which the crate does not split.
    pub struct TwanIdentifier<'a> "8.100" { fields { octets "TWAN Identifier": Rest<'a> } }
    /// ULI Timestamp (§8.101): its octets, which the crate does not split.
    pub struct UliTimestamp<'a> "8.101" { fields { octets "ULI Timestamp": Rest<'a> } }
    /// MBMS Flags (§8.102): its octets, which the crate does not split.
    pub struct MbmsFlags<'a> "8.102" { fields { octets "MBMS Flags": Rest<'a> } }
    /// RAN/NAS Cause (§8.103): its octets, which the crate does not split.
    pub struct RanNasCause<'a> "8.103" { fields { octets "RAN/NAS Cause": Rest<'a> } }
    /// CN Operator Selection Entity (§8.104): its octets, which the crate does not split.
    pub struct CnOperatorSelectionEntity<'a> "8.104" { fields { octets "CN Operator Selection Entity": Rest<'a> } }
    /// Trusted WLAN Mode Indication (§8.105): its octets, which the crate does not split.
    pub struct TrustedWlanModeIndication<'a> "8.105" { fields { octets "Trusted WLAN Mode Indication": Rest<'a> } }
    /// Node Number (§8.106): its octets, which the crate does not split.
    pub struct NodeNumber<'a> "8.106" { fields { octets "Node Number": Rest<'a> } }
    /// Node Identifier (§8.107): its octets, which the crate does not split.
    pub struct NodeIdentifier<'a> "8.107" { fields { octets "Node Identifier": Rest<'a> } }
    /// Presence Reporting Area Action (§8.108): its octets, which the crate does not split.
    pub struct PresenceReportingAreaAction<'a> "8.108" { fields { octets "Presence Reporting Area Action": Rest<'a> } }
    /// Presence Reporting Area Information (§8.109): its octets, which the crate does not split.
    pub struct PresenceReportingAreaInformation<'a> "8.109" { fields { octets "Presence Reporting Area Information": Rest<'a> } }
    /// TWAN Identifier Timestamp (§8.110): its octets, which the crate does not split.
    pub struct TwanIdentifierTimestamp<'a> "8.110" { fields { octets "TWAN Identifier Timestamp": Rest<'a> } }
    /// Metric (§8.113): its octets, which the crate does not split.
    pub struct Metric<'a> "8.113" { fields { octets "Metric": Rest<'a> } }
    /// Sequence Number (§8.114): its octets, which the crate does not split.
    pub struct SequenceNumber<'a> "8.114" { fields { octets "Sequence Number": Rest<'a> } }
    /// APN and Relative Capacity (§8.115): its octets, which the crate does not split.
    pub struct ApnAndRelativeCapacity<'a> "8.115" { fields { octets "APN and Relative Capacity": Rest<'a> } }
    /// WLAN Offloadability Indication (§8.116): its octets, which the crate does not split.
    pub struct WlanOffloadabilityIndication<'a> "8.116" { fields { octets "WLAN Offloadability Indication": Rest<'a> } }
    /// Paging and Service Information (§8.117): its octets, which the crate does not split.
    pub struct PagingAndServiceInformation<'a> "8.117" { fields { octets "Paging and Service Information": Rest<'a> } }
    /// Integer Number (§8.118): its octets, which the crate does not split.
    pub struct IntegerNumber<'a> "8.118" { fields { octets "Integer Number": Rest<'a> } }
    /// Millisecond Time Stamp (§8.119): its octets, which the crate does not split.
    pub struct MillisecondTimeStamp<'a> "8.119" { fields { octets "Millisecond Time Stamp": Rest<'a> } }
    /// Monitoring Event Information (§8.120): its octets, which the crate does not split.
    pub struct MonitoringEventInformation<'a> "8.120" { fields { octets "Monitoring Event Information": Rest<'a> } }
    /// ECGI List (§8.121): its octets, which the crate does not split.
    pub struct EcgiList<'a> "8.121" { fields { octets "ECGI List": Rest<'a> } }
    /// Remote User ID (§8.123): its octets, which the crate does not split.
    pub struct RemoteUserId<'a> "8.123" { fields { octets "Remote User ID": Rest<'a> } }
    /// Remote UE IP information (§8.124): its octets, which the crate does not split.
    pub struct RemoteUeIpInformation<'a> "8.124" { fields { octets "Remote UE IP information": Rest<'a> } }
    /// CIoT Optimizations Support Indication (§8.125): its octets, which the crate does not split.
    pub struct CiotOptimizationsSupportIndication<'a> "8.125" { fields { octets "CIoT Optimizations Support Indication": Rest<'a> } }
    /// Header Compression Configuration (§8.127): its octets, which the crate does not split.
    pub struct HeaderCompressionConfiguration<'a> "8.127" { fields { octets "Header Compression Configuration": Rest<'a> } }
    /// Extended Protocol Configuration Options (ePCO) (§8.128): its octets, which the crate does not split.
    pub struct ExtendedProtocolConfigurationOptions<'a> "8.128" { fields { octets "Extended Protocol Configuration Options (ePCO)": SecretRest<'a> } }
    /// Serving PLMN Rate Control (§8.129): its octets, which the crate does not split.
    pub struct ServingPlmnRateControl<'a> "8.129" { fields { octets "Serving PLMN Rate Control": Rest<'a> } }
    /// Counter (§8.130): its octets, which the crate does not split.
    pub struct Counter<'a> "8.130" { fields { octets "Counter": Rest<'a> } }
    /// Mapped UE Usage Type (§8.131): its octets, which the crate does not split.
    pub struct MappedUeUsageType<'a> "8.131" { fields { octets "Mapped UE Usage Type": Rest<'a> } }
    /// Secondary RAT Usage Data Report (§8.132): its octets, which the crate does not split.
    pub struct SecondaryRatUsageDataReport<'a> "8.132" { fields { octets "Secondary RAT Usage Data Report": Rest<'a> } }
    /// UP Function Selection Indication Flags (§8.133): its octets, which the crate does not split.
    pub struct UpFunctionSelectionIndicationFlags<'a> "8.133" { fields { octets "UP Function Selection Indication Flags": Rest<'a> } }
    /// Maximum Packet Loss Rate (§8.134): its octets, which the crate does not split.
    pub struct MaximumPacketLossRate<'a> "8.134" { fields { octets "Maximum Packet Loss Rate": Rest<'a> } }
    /// APN Rate Control Status (§8.135): its octets, which the crate does not split.
    pub struct ApnRateControlStatus<'a> "8.135" { fields { octets "APN Rate Control Status": Rest<'a> } }
    /// Extended Trace Information (§8.136): its octets, which the crate does not split.
    pub struct ExtendedTraceInformation<'a> "8.136" { fields { octets "Extended Trace Information": Rest<'a> } }
    /// Monitoring Event Extension Information (§8.137): its octets, which the crate does not split.
    pub struct MonitoringEventExtensionInformation<'a> "8.137" { fields { octets "Monitoring Event Extension Information": Rest<'a> } }
    /// Additional RRM Policy Index (§8.138): its octets, which the crate does not split.
    pub struct AdditionalRrmPolicyIndex<'a> "8.138" { fields { octets "Additional RRM Policy Index": Rest<'a> } }
    /// Services Authorized (§8.141): its octets, which the crate does not split.
    pub struct ServicesAuthorized<'a> "8.141" { fields { octets "Services Authorized": Rest<'a> } }
    /// Bit Rate (§8.142): its octets, which the crate does not split.
    pub struct BitRate<'a> "8.142" { fields { octets "Bit Rate": Rest<'a> } }
    /// PC5 QoS Flow (§8.143): its octets, which the crate does not split.
    pub struct Pc5QosFlow<'a> "8.143" { fields { octets "PC5 QoS Flow": Rest<'a> } }
    /// SGi PtP Tunnel Address (§8.144): its octets, which the crate does not split.
    pub struct SgiPtpTunnelAddress<'a> "8.144" { fields { octets "SGi PtP Tunnel Address": Rest<'a> } }
    /// PGW FQDN (§8.146): its octets, which the crate does not split.
    pub struct PgwFqdn<'a> "8.146" { fields { octets "PGW FQDN": Rest<'a> } }
    /// Group Id (§8.147): its octets, which the crate does not split.
    pub struct GroupId<'a> "8.147" { fields { octets "Group Id": Rest<'a> } }
    /// PSCell ID (§8.148): its octets, which the crate does not split.
    pub struct PscellId<'a> "8.148" { fields { octets "PSCell ID": Rest<'a> } }
    /// UP Security Policy (§8.149): its octets, which the crate does not split.
    pub struct UpSecurityPolicy<'a> "8.149" { fields { octets "UP Security Policy": Rest<'a> } }
    /// Alternative IMSI (§8.150): its octets, which the crate does not split.
    pub struct AlternativeImsi<'a> "8.150" { fields { octets "Alternative IMSI": Rest<'a> } }
    /// NF Instance ID (§8.151): its octets, which the crate does not split.
    pub struct NfInstanceId<'a> "8.151" { fields { octets "NF Instance ID": Rest<'a> } }
    /// Timer in Seconds (§8.152): its octets, which the crate does not split.
    pub struct TimerInSeconds<'a> "8.152" { fields { octets "Timer in Seconds": Rest<'a> } }
    /// MDT Configuration NR (§8.153): its octets, which the crate does not split.
    pub struct MdtConfigurationNr<'a> "8.153" { fields { octets "MDT Configuration NR": Rest<'a> } }
    /// URI (§8.154): its octets, which the crate does not split.
    pub struct Uri<'a> "8.154" { fields { octets "URI": Rest<'a> } }
    /// Private Extension (§8.67): its octets, which the crate does not split.
    pub struct PrivateExtension<'a> "8.67" { fields { octets "Private Extension": Rest<'a> } }
}

listed_value!(
    Imsi<'a>,
    Cause,
    Recovery,
    StnSr<'a>,
    SrvccCause<'a>,
    Apn<'a>,
    Ambr,
    Ebi,
    IpAddress<'a>,
    Mei<'a>,
    Msisdn<'a>,
    Indication,
    Pco<'a>,
    Paa,
    BearerLevelQualityOfService,
    FlowQualityOfService<'a>,
    RatType,
    ServingNetwork,
    EpsBearerLevelTrafficFlowTemplate<'a>,
    Tad<'a>,
    Uli,
    FTeid,
    Tmsi<'a>,
    GlobalCnId<'a>,
    S103pdf<'a>,
    S1udf<'a>,
    DelayValue,
    ChargingId,
    ChargingCharacteristics,
    TraceInformation<'a>,
    BearerFlags,
    PdnType,
    ProcedureTransactionId<'a>,
    MmContextGsmKeyAndTriplets<'a>,
    MmContextUmtsKeyUsedCipherAndQuintuplets<'a>,
    MmContextGsmKeyUsedCipherAndQuintuplets<'a>,
    MmContextUmtsKeyAndQuintuplets<'a>,
    MmContextEpsSecurityContextQuadrupletsAndQuintuplets<'a>,
    MmContextUmtsKeyQuadrupletsAndQuintuplets<'a>,
    PduNumbers<'a>,
    PTmsi<'a>,
    PTmsiSignature<'a>,
    HopCounter<'a>,
    UeTimeZone,
    TraceReference<'a>,
    CompleteRequestMessage<'a>,
    Guti<'a>,
    FContainer<'a>,
    FCause<'a>,
    PlmnId<'a>,
    TargetIdentification<'a>,
    PacketFlowId<'a>,
    RabContext<'a>,
    SourceRncPdcpContextInfo<'a>,
    PortNumber,
    ApnRestriction,
    SelectionMode,
    SourceIdentification<'a>,
    ChangeReportingAction<'a>,
    FqCsid,
    ChannelNeeded<'a>,
    EmlppPriority<'a>,
    NodeType,
    Fqdn<'a>,
    Ti<'a>,
    MbmsSessionDuration<'a>,
    MbmsServiceArea<'a>,
    MbmsSessionIdentifier<'a>,
    MbmsFlowIdentifier<'a>,
    MbmsIpMulticastDistribution<'a>,
    MbmsDistributionAcknowledge<'a>,
    RfspIndex<'a>,
    Uci<'a>,
    CsgInformationReportingAction<'a>,
    CsgId<'a>,
    Cmi<'a>,
    ServiceIndicator<'a>,
    DetachType<'a>,
    Ldn<'a>,
    NodeFeatures,
    MbmsTimeToDataTransfer<'a>,
    Throttling<'a>,
    Arp,
    EpcTimer,
    SignallingPriorityIndication,
    Tmgi<'a>,
    AdditionalMmContextForSrvcc<'a>,
    AdditionalFlagsForSrvcc<'a>,
    MdtConfiguration<'a>,
    Apco<'a>,
    AbsoluteTimeOfMbmsDataTransfer<'a>,
    HENbInformationReporting<'a>,
    Ip4cp<'a>,
    ChangeToReportFlags<'a>,
    ActionIndication<'a>,
    TwanIdentifier<'a>,
    UliTimestamp<'a>,
    MbmsFlags<'a>,
    RanNasCause<'a>,
    CnOperatorSelectionEntity<'a>,
    TrustedWlanModeIndication<'a>,
    NodeNumber<'a>,
    NodeIdentifier<'a>,
    PresenceReportingAreaAction<'a>,
    PresenceReportingAreaInformation<'a>,
    TwanIdentifierTimestamp<'a>,
    Metric<'a>,
    SequenceNumber<'a>,
    ApnAndRelativeCapacity<'a>,
    WlanOffloadabilityIndication<'a>,
    PagingAndServiceInformation<'a>,
    IntegerNumber<'a>,
    MillisecondTimeStamp<'a>,
    MonitoringEventInformation<'a>,
    EcgiList<'a>,
    RemoteUserId<'a>,
    RemoteUeIpInformation<'a>,
    CiotOptimizationsSupportIndication<'a>,
    HeaderCompressionConfiguration<'a>,
    ExtendedProtocolConfigurationOptions<'a>,
    ServingPlmnRateControl<'a>,
    Counter<'a>,
    MappedUeUsageType<'a>,
    SecondaryRatUsageDataReport<'a>,
    UpFunctionSelectionIndicationFlags<'a>,
    MaximumPacketLossRate<'a>,
    ApnRateControlStatus<'a>,
    ExtendedTraceInformation<'a>,
    MonitoringEventExtensionInformation<'a>,
    AdditionalRrmPolicyIndex<'a>,
    ServicesAuthorized<'a>,
    BitRate<'a>,
    Pc5QosFlow<'a>,
    SgiPtpTunnelAddress<'a>,
    PgwFqdn<'a>,
    GroupId<'a>,
    PscellId<'a>,
    UpSecurityPolicy<'a>,
    AlternativeImsi<'a>,
    NfInstanceId<'a>,
    TimerInSeconds<'a>,
    MdtConfigurationNr<'a>,
    Uri<'a>,
    PrivateExtension<'a>,
);
