gtpv2c_layout! {
    /// STN-SR (TS 29.280), as octets.
    pub struct StnSr<'a> "TS 29.280" { fields { octets "STN-SR": Rest<'a> } }
    /// SRVCC Cause (TS 29.280), as octets.
    pub struct SrvccCause<'a> "TS 29.280" { fields { octets "SRVCC Cause": Rest<'a> } }
    /// IP Address (§8.9), as octets.
    pub struct IpAddress<'a> "8.9" { fields { octets "IP Address": Rest<'a> } }
    /// Protocol Configuration Options (PCO) (§8.13), as octets.
    pub struct Pco<'a> "8.13" { fields { octets "Protocol Configuration Options (PCO)": SecretRest<'a> } }
    /// Flow Quality of Service (Flow QoS) (§8.16), as octets.
    pub struct FlowQualityOfService<'a> "8.16" { fields { octets "Flow Quality of Service (Flow QoS)": Rest<'a> } }
    /// TMSI (§8.23), as octets.
    pub struct Tmsi<'a> "8.23" { fields { octets "TMSI": Rest<'a> } }
    /// Global CN-Id (§8.24), as octets.
    pub struct GlobalCnId<'a> "8.24" { fields { octets "Global CN-Id": Rest<'a> } }
    /// S103 PDN Data Forwarding Info (S103PDF) (§8.25), as octets.
    pub struct S103pdf<'a> "8.25" { fields { octets "S103 PDN Data Forwarding Info (S103PDF)": Rest<'a> } }
    /// S1-U Data Forwarding Info (S1UDF) (§8.26), as octets.
    pub struct S1udf<'a> "8.26" { fields { octets "S1-U Data Forwarding Info (S1UDF)": Rest<'a> } }
    /// Procedure Transaction ID (§8.35), as octets.
    pub struct ProcedureTransactionId<'a> "8.35" { fields { octets "Procedure Transaction ID": Rest<'a> } }
    /// MM Context (GSM Key and Triplets) (§8.38), as octets.
    pub struct MmContextGsmKeyAndTriplets<'a> "8.38" { fields { octets "MM Context (GSM Key and Triplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key, Used Cipher and Quintuplets) (§8.38), as octets.
    pub struct MmContextUmtsKeyUsedCipherAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key, Used Cipher and Quintuplets)": SecretRest<'a> } }
    /// MM Context (GSM Key, Used Cipher and Quintuplets) (§8.38), as octets.
    pub struct MmContextGsmKeyUsedCipherAndQuintuplets<'a> "8.38" { fields { octets "MM Context (GSM Key, Used Cipher and Quintuplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key and Quintuplets) (§8.38), as octets.
    pub struct MmContextUmtsKeyAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key and Quintuplets)": SecretRest<'a> } }
    /// MM Context (UMTS Key, Quadruplets and Quintuplets) (§8.38), as octets.
    pub struct MmContextUmtsKeyQuadrupletsAndQuintuplets<'a> "8.38" { fields { octets "MM Context (UMTS Key, Quadruplets and Quintuplets)": SecretRest<'a> } }
    /// PDU Numbers (§8.40), as octets.
    pub struct PduNumbers<'a> "8.40" { fields { octets "PDU Numbers": Rest<'a> } }
    /// P-TMSI (§8.41), as octets.
    pub struct PTmsi<'a> "8.41" { fields { octets "P-TMSI": Rest<'a> } }
    /// P-TMSI Signature (§8.42), as octets.
    pub struct PTmsiSignature<'a> "8.42" { fields { octets "P-TMSI Signature": Rest<'a> } }
    /// Hop Counter (§8.43), as octets.
    pub struct HopCounter<'a> "8.43" { fields { octets "Hop Counter": Rest<'a> } }
    /// Trace Reference (§8.45), as octets.
    pub struct TraceReference<'a> "8.45" { fields { octets "Trace Reference": Rest<'a> } }
    /// Complete Request Message (§8.46), as octets.
    pub struct CompleteRequestMessage<'a> "8.46" { fields { octets "Complete Request Message": SecretRest<'a> } }
    /// GUTI (§8.47), as octets.
    pub struct Guti<'a> "8.47" { fields { octets "GUTI": Rest<'a> } }
    /// F-Container (§8.48), as octets.
    pub struct FContainer<'a> "8.48" { fields { octets "F-Container": SecretRest<'a> } }
    /// F-Cause (§8.49), as octets.
    pub struct FCause<'a> "8.49" { fields { octets "F-Cause": Rest<'a> } }
    /// PLMN ID (§8.50), as octets.
    pub struct PlmnId<'a> "8.50" { fields { octets "PLMN ID": Rest<'a> } }
    /// Target Identification (§8.51), as octets.
    pub struct TargetIdentification<'a> "8.51" { fields { octets "Target Identification": Rest<'a> } }
    /// Packet Flow ID (§8.53), as octets.
    pub struct PacketFlowId<'a> "8.53" { fields { octets "Packet Flow ID": Rest<'a> } }
    /// RAB Context (§8.54), as octets.
    pub struct RabContext<'a> "8.54" { fields { octets "RAB Context": Rest<'a> } }
    /// Source RNC PDCP Context Info (§8.55), as octets.
    pub struct SourceRncPdcpContextInfo<'a> "8.55" { fields { octets "Source RNC PDCP Context Info": Rest<'a> } }
    /// Source Identification (§8.59), as octets.
    pub struct SourceIdentification<'a> "8.59" { fields { octets "Source Identification": Rest<'a> } }
    /// Change Reporting Action (§8.61), as octets.
    pub struct ChangeReportingAction<'a> "8.61" { fields { octets "Change Reporting Action": Rest<'a> } }
    /// Channel needed (§8.63), as octets.
    pub struct ChannelNeeded<'a> "8.63" { fields { octets "Channel needed": Rest<'a> } }
    /// eMLPP Priority (§8.64), as octets.
    pub struct EmlppPriority<'a> "8.64" { fields { octets "eMLPP Priority": Rest<'a> } }
    /// Transaction Identifier (TI) (§8.68), as octets.
    pub struct Ti<'a> "8.68" { fields { octets "Transaction Identifier (TI)": Rest<'a> } }
    /// MBMS Session Duration (§8.69), as octets.
    pub struct MbmsSessionDuration<'a> "8.69" { fields { octets "MBMS Session Duration": Rest<'a> } }
    /// MBMS Service Area (§8.70), as octets.
    pub struct MbmsServiceArea<'a> "8.70" { fields { octets "MBMS Service Area": Rest<'a> } }
    /// MBMS Session Identifier (§8.71), as octets.
    pub struct MbmsSessionIdentifier<'a> "8.71" { fields { octets "MBMS Session Identifier": Rest<'a> } }
    /// MBMS Flow Identifier (§8.72), as octets.
    pub struct MbmsFlowIdentifier<'a> "8.72" { fields { octets "MBMS Flow Identifier": Rest<'a> } }
    /// MBMS IP Multicast Distribution (§8.73), as octets.
    pub struct MbmsIpMulticastDistribution<'a> "8.73" { fields { octets "MBMS IP Multicast Distribution": Rest<'a> } }
    /// MBMS Distribution Acknowledge (§8.74), as octets.
    pub struct MbmsDistributionAcknowledge<'a> "8.74" { fields { octets "MBMS Distribution Acknowledge": Rest<'a> } }
    /// RFSP Index (§8.77), as octets.
    pub struct RfspIndex<'a> "8.77" { fields { octets "RFSP Index": Rest<'a> } }
    /// User CSG Information (UCI) (§8.75), as octets.
    pub struct Uci<'a> "8.75" { fields { octets "User CSG Information (UCI)": Rest<'a> } }
    /// CSG Information Reporting Action (§8.76), as octets.
    pub struct CsgInformationReportingAction<'a> "8.76" { fields { octets "CSG Information Reporting Action": Rest<'a> } }
    /// CSG ID (§8.78), as octets.
    pub struct CsgId<'a> "8.78" { fields { octets "CSG ID": Rest<'a> } }
    /// CSG Membership Indication (CMI) (§8.79), as octets.
    pub struct Cmi<'a> "8.79" { fields { octets "CSG Membership Indication (CMI)": Rest<'a> } }
    /// Service indicator (§8.80), as octets.
    pub struct ServiceIndicator<'a> "8.80" { fields { octets "Service indicator": Rest<'a> } }
    /// Detach Type (§8.81), as octets.
    pub struct DetachType<'a> "8.81" { fields { octets "Detach Type": Rest<'a> } }
    /// Local Distinguished Name (LDN) (§8.82), as octets.
    pub struct Ldn<'a> "8.82" { fields { octets "Local Distinguished Name (LDN)": Rest<'a> } }
    /// MBMS Time to Data Transfer (§8.84), as octets.
    pub struct MbmsTimeToDataTransfer<'a> "8.84" { fields { octets "MBMS Time to Data Transfer": Rest<'a> } }
    /// Throttling (§8.85), as octets.
    pub struct Throttling<'a> "8.85" { fields { octets "Throttling": Rest<'a> } }
    /// Temporary Mobile Group Identity (TMGI) (§8.89), as octets.
    pub struct Tmgi<'a> "8.89" { fields { octets "Temporary Mobile Group Identity (TMGI)": Rest<'a> } }
    /// Additional MM context for SRVCC (§8.90), as octets.
    pub struct AdditionalMmContextForSrvcc<'a> "8.90" { fields { octets "Additional MM context for SRVCC": Rest<'a> } }
    /// Additional flags for SRVCC (§8.91), as octets.
    pub struct AdditionalFlagsForSrvcc<'a> "8.91" { fields { octets "Additional flags for SRVCC": Rest<'a> } }
    /// MDT Configuration (§8.93), as octets.
    pub struct MdtConfiguration<'a> "8.93" { fields { octets "MDT Configuration": Rest<'a> } }
    /// Additional Protocol Configuration Options (APCO) (§8.94), as octets.
    pub struct Apco<'a> "8.94" { fields { octets "Additional Protocol Configuration Options (APCO)": SecretRest<'a> } }
    /// Absolute Time of MBMS Data Transfer (§8.95), as octets.
    pub struct AbsoluteTimeOfMbmsDataTransfer<'a> "8.95" { fields { octets "Absolute Time of MBMS Data Transfer": Rest<'a> } }
    /// H(e)NB Information Reporting (§8.96), as octets.
    pub struct HENbInformationReporting<'a> "8.96" { fields { octets "H(e)NB Information Reporting": Rest<'a> } }
    /// IPv4 Configuration Parameters (IP4CP) (§8.97), as octets.
    pub struct Ip4cp<'a> "8.97" { fields { octets "IPv4 Configuration Parameters (IP4CP)": Rest<'a> } }
    /// Change to Report Flags (§8.98), as octets.
    pub struct ChangeToReportFlags<'a> "8.98" { fields { octets "Change to Report Flags": Rest<'a> } }
    /// Action Indication (§8.99), as octets.
    pub struct ActionIndication<'a> "8.99" { fields { octets "Action Indication": Rest<'a> } }
    /// TWAN Identifier (§8.100), as octets.
    pub struct TwanIdentifier<'a> "8.100" { fields { octets "TWAN Identifier": Rest<'a> } }
    /// ULI Timestamp (§8.101), as octets.
    pub struct UliTimestamp<'a> "8.101" { fields { octets "ULI Timestamp": Rest<'a> } }
    /// MBMS Flags (§8.102), as octets.
    pub struct MbmsFlags<'a> "8.102" { fields { octets "MBMS Flags": Rest<'a> } }
    /// RAN/NAS Cause (§8.103), as octets.
    pub struct RanNasCause<'a> "8.103" { fields { octets "RAN/NAS Cause": Rest<'a> } }
    /// CN Operator Selection Entity (§8.104), as octets.
    pub struct CnOperatorSelectionEntity<'a> "8.104" { fields { octets "CN Operator Selection Entity": Rest<'a> } }
    /// Trusted WLAN Mode Indication (§8.105), as octets.
    pub struct TrustedWlanModeIndication<'a> "8.105" { fields { octets "Trusted WLAN Mode Indication": Rest<'a> } }
    /// Node Number (§8.106), as octets.
    pub struct NodeNumber<'a> "8.106" { fields { octets "Node Number": Rest<'a> } }
    /// Node Identifier (§8.107), as octets.
    pub struct NodeIdentifier<'a> "8.107" { fields { octets "Node Identifier": Rest<'a> } }
    /// Presence Reporting Area Action (§8.108), as octets.
    pub struct PresenceReportingAreaAction<'a> "8.108" { fields { octets "Presence Reporting Area Action": Rest<'a> } }
    /// Presence Reporting Area Information (§8.109), as octets.
    pub struct PresenceReportingAreaInformation<'a> "8.109" { fields { octets "Presence Reporting Area Information": Rest<'a> } }
    /// TWAN Identifier Timestamp (§8.110), as octets.
    pub struct TwanIdentifierTimestamp<'a> "8.110" { fields { octets "TWAN Identifier Timestamp": Rest<'a> } }
    /// Metric (§8.113), as octets.
    pub struct Metric<'a> "8.113" { fields { octets "Metric": Rest<'a> } }
    /// Sequence Number (§8.114), as octets.
    pub struct SequenceNumber<'a> "8.114" { fields { octets "Sequence Number": Rest<'a> } }
    /// APN and Relative Capacity (§8.115), as octets.
    pub struct ApnAndRelativeCapacity<'a> "8.115" { fields { octets "APN and Relative Capacity": Rest<'a> } }
    /// WLAN Offloadability Indication (§8.116), as octets.
    pub struct WlanOffloadabilityIndication<'a> "8.116" { fields { octets "WLAN Offloadability Indication": Rest<'a> } }
    /// Paging and Service Information (§8.117), as octets.
    pub struct PagingAndServiceInformation<'a> "8.117" { fields { octets "Paging and Service Information": Rest<'a> } }
    /// Integer Number (§8.118), as octets.
    pub struct IntegerNumber<'a> "8.118" { fields { octets "Integer Number": Rest<'a> } }
    /// Millisecond Time Stamp (§8.119), as octets.
    pub struct MillisecondTimeStamp<'a> "8.119" { fields { octets "Millisecond Time Stamp": Rest<'a> } }
    /// Monitoring Event Information (§8.120), as octets.
    pub struct MonitoringEventInformation<'a> "8.120" { fields { octets "Monitoring Event Information": Rest<'a> } }
    /// ECGI List (§8.121), as octets.
    pub struct EcgiList<'a> "8.121" { fields { octets "ECGI List": Rest<'a> } }
    /// Remote User ID (§8.123), as octets.
    pub struct RemoteUserId<'a> "8.123" { fields { octets "Remote User ID": Rest<'a> } }
    /// Remote UE IP information (§8.124), as octets.
    pub struct RemoteUeIpInformation<'a> "8.124" { fields { octets "Remote UE IP information": Rest<'a> } }
    /// CIoT Optimizations Support Indication (§8.125), as octets.
    pub struct CiotOptimizationsSupportIndication<'a> "8.125" { fields { octets "CIoT Optimizations Support Indication": Rest<'a> } }
    /// Header Compression Configuration (§8.127), as octets.
    pub struct HeaderCompressionConfiguration<'a> "8.127" { fields { octets "Header Compression Configuration": Rest<'a> } }
    /// Extended Protocol Configuration Options (ePCO) (§8.128), as octets.
    pub struct ExtendedProtocolConfigurationOptions<'a> "8.128" { fields { octets "Extended Protocol Configuration Options (ePCO)": SecretRest<'a> } }
    /// Serving PLMN Rate Control (§8.129), as octets.
    pub struct ServingPlmnRateControl<'a> "8.129" { fields { octets "Serving PLMN Rate Control": Rest<'a> } }
    /// Counter (§8.130), as octets.
    pub struct Counter<'a> "8.130" { fields { octets "Counter": Rest<'a> } }
    /// Mapped UE Usage Type (§8.131), as octets.
    pub struct MappedUeUsageType<'a> "8.131" { fields { octets "Mapped UE Usage Type": Rest<'a> } }
    /// Secondary RAT Usage Data Report (§8.132), as octets.
    pub struct SecondaryRatUsageDataReport<'a> "8.132" { fields { octets "Secondary RAT Usage Data Report": Rest<'a> } }
    /// UP Function Selection Indication Flags (§8.133), as octets.
    pub struct UpFunctionSelectionIndicationFlags<'a> "8.133" { fields { octets "UP Function Selection Indication Flags": Rest<'a> } }
    /// Maximum Packet Loss Rate (§8.134), as octets.
    pub struct MaximumPacketLossRate<'a> "8.134" { fields { octets "Maximum Packet Loss Rate": Rest<'a> } }
    /// APN Rate Control Status (§8.135), as octets.
    pub struct ApnRateControlStatus<'a> "8.135" { fields { octets "APN Rate Control Status": Rest<'a> } }
    /// Extended Trace Information (§8.136), as octets.
    pub struct ExtendedTraceInformation<'a> "8.136" { fields { octets "Extended Trace Information": Rest<'a> } }
    /// Monitoring Event Extension Information (§8.137), as octets.
    pub struct MonitoringEventExtensionInformation<'a> "8.137" { fields { octets "Monitoring Event Extension Information": Rest<'a> } }
    /// Additional RRM Policy Index (§8.138), as octets.
    pub struct AdditionalRrmPolicyIndex<'a> "8.138" { fields { octets "Additional RRM Policy Index": Rest<'a> } }
    /// Services Authorized (§8.141), as octets.
    pub struct ServicesAuthorized<'a> "8.141" { fields { octets "Services Authorized": Rest<'a> } }
    /// Bit Rate (§8.142), as octets.
    pub struct BitRate<'a> "8.142" { fields { octets "Bit Rate": Rest<'a> } }
    /// PC5 QoS Flow (§8.143), as octets.
    pub struct Pc5QosFlow<'a> "8.143" { fields { octets "PC5 QoS Flow": Rest<'a> } }
    /// SGi PtP Tunnel Address (§8.144), as octets.
    pub struct SgiPtpTunnelAddress<'a> "8.144" { fields { octets "SGi PtP Tunnel Address": Rest<'a> } }
    /// PGW FQDN (§8.146), as octets.
    pub struct PgwFqdn<'a> "8.146" { fields { octets "PGW FQDN": Rest<'a> } }
    /// Group Id (§8.147), as octets.
    pub struct GroupId<'a> "8.147" { fields { octets "Group Id": Rest<'a> } }
    /// PSCell ID (§8.148), as octets.
    pub struct PscellId<'a> "8.148" { fields { octets "PSCell ID": Rest<'a> } }
    /// UP Security Policy (§8.149), as octets.
    pub struct UpSecurityPolicy<'a> "8.149" { fields { octets "UP Security Policy": Rest<'a> } }
    /// Alternative IMSI (§8.150), as octets.
    pub struct AlternativeImsi<'a> "8.150" { fields { octets "Alternative IMSI": Rest<'a> } }
    /// NF Instance ID (§8.151), as octets.
    pub struct NfInstanceId<'a> "8.151" { fields { octets "NF Instance ID": Rest<'a> } }
    /// Timer in Seconds (§8.152), as octets.
    pub struct TimerInSeconds<'a> "8.152" { fields { octets "Timer in Seconds": Rest<'a> } }
    /// MDT Configuration NR (§8.153), as octets.
    pub struct MdtConfigurationNr<'a> "8.153" { fields { octets "MDT Configuration NR": Rest<'a> } }
    /// URI (§8.154), as octets.
    pub struct Uri<'a> "8.154" { fields { octets "URI": Rest<'a> } }
    /// Private Extension (§8.67), as octets. A message keeps it in `raw`.
    pub struct PrivateExtension<'a> "8.67" { fields { octets "Private Extension": Rest<'a> } }
}

